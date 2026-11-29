use async_trait::async_trait;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc::UnboundedSender;
use singularity_core::bridge::{AppTransport, ShellBridge};
use singularity_core::error::{CoreError, Result};
use singularity_protocol::constants::SINGULARITY_APP_SOCKET;
use singularity_protocol::{
    AppAuthOutcome, AppAuthRequest, AuthProgressEvent, DevicePairingInfo, InboundAppSync,
    OutboundAppSync,
};
use crate::transport::AdbTunnel;

/// Concrete `AppTransport` routing typed companion calls over ADB UNIX tunnels and TCP :2828.
pub struct DaemonAppTransport {
    serial: String,
    shell: Arc<ShellBridge>,
}

impl DaemonAppTransport {
    pub fn new(serial: impl Into<String>, shell: Arc<ShellBridge>) -> Self {
        Self { serial: serial.into(), shell }
    }

    async fn send_json_request(&self, payload: &serde_json::Value) -> Result<serde_json::Value> {
        let stream = AdbTunnel::connect_unix(&self.serial, SINGULARITY_APP_SOCKET)
            .await
            .map_err(|e| CoreError::BridgeFailure { bridge: "AppBridge", message: e.to_string() })?;
        let (read_half, mut write_half) = stream.into_split();
        let line = serde_json::to_string(payload)?;
        write_half
            .write_all(format!("{line}\n").as_bytes())
            .await
            .map_err(|e| CoreError::BridgeFailure { bridge: "AppBridge", message: e.to_string() })?;
        let _ = write_half.flush().await;

        let mut reader = BufReader::new(read_half);
        let mut resp = String::new();
        reader
            .read_line(&mut resp)
            .await
            .map_err(|e| CoreError::BridgeFailure { bridge: "AppBridge", message: e.to_string() })?;
        Ok(serde_json::from_str(&resp).unwrap_or(serde_json::Value::Null))
    }
}

#[async_trait]
impl AppTransport for DaemonAppTransport {
    async fn authenticate(
        &self,
        req: AppAuthRequest,
        progress_tx: UnboundedSender<AuthProgressEvent>,
    ) -> Result<AppAuthOutcome> {
        let _ = self.shell.start_app_service().await;
        if let Some(name) = crate::transport::pairing::get_paired_device_name(&self.serial) {
            let _ = progress_tx.send(AuthProgressEvent::Ready { device_name: Some(name) });
        }
        let res = crate::biometric::authenticate(&self.serial, &req.reason, req.timeout_secs, move |ev| {
            let _ = progress_tx.send(ev);
        })
        .await
        .map_err(|e| CoreError::BridgeFailure { bridge: "AppBridge", message: e.to_string() })?;

        Ok(AppAuthOutcome { success: res.0, failed_attempts: res.1, reason: res.2 })
    }

    async fn cancel_auth(&self) -> Result<()> {
        crate::biometric::cancel(&self.serial)
            .await
            .map_err(|e| CoreError::BridgeFailure { bridge: "AppBridge", message: e.to_string() })
    }

    async fn set_find_ring(&self, ring: bool) -> Result<()> {
        crate::find::set_ring_request(ring);
        let serial = self.serial.clone();
        tokio::spawn(async move {
            crate::find::send_direct_tcp_ring(&serial, ring).await;
        });
        Ok(())
    }

    async fn exchange_session_sync(&self, _outbound: OutboundAppSync) -> Result<InboundAppSync> {
        Ok(InboundAppSync::default())
    }

    async fn send_feature_message(
        &self,
        feature: &str,
        action: &str,
        payload: serde_json::Value,
    ) -> Result<()> {
        let stream = AdbTunnel::connect_unix(&self.serial, SINGULARITY_APP_SOCKET)
            .await
            .map_err(|e| CoreError::BridgeFailure { bridge: "AppBridge", message: e.to_string() })?;
        let (_, mut write_half) = stream.into_split();
        let line = serde_json::to_string(&serde_json::json!({
            "action": "feature_message",
            "feature": feature,
            "event": action,
            "payload": payload,
        }))?;
        write_half
            .write_all(format!("{line}\n").as_bytes())
            .await
            .map_err(|e| CoreError::BridgeFailure { bridge: "AppBridge", message: e.to_string() })?;
        let _ = write_half.flush().await;
        Ok(())
    }

    async fn request_feature(
        &self,
        feature: &str,
        action: &str,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value> {
        self.send_json_request(&serde_json::json!({
            "action": "feature_request",
            "feature": feature,
            "event": action,
            "payload": payload,
        }))
        .await
    }

    async fn pair_device(&self) -> Result<DevicePairingInfo> {
        let _ = self.shell.start_app_service().await;
        let resp = self.send_json_request(&serde_json::json!({"action": "pair"})).await?;
        parse_pair_response(resp)
    }
}

fn parse_pair_response(resp: serde_json::Value) -> Result<DevicePairingInfo> {
    if resp.get("status").and_then(|s| s.as_str()) != Some("ok") {
        let msg = resp.get("reason").and_then(|r| r.as_str()).unwrap_or("Companion pair handshake failed");
        return Err(CoreError::BridgeFailure { bridge: "AppBridge", message: msg.into() });
    }
    let info: DevicePairingInfo = serde_json::from_value(resp).map_err(|e| CoreError::BridgeFailure {
        bridge: "AppBridge",
        message: format!("Invalid pairing payload: {e}"),
    })?;
    if info.device_id.trim().is_empty() || info.public_key.trim().is_empty() {
        return Err(CoreError::BridgeFailure {
            bridge: "AppBridge",
            message: "Pairing payload missing device_id or public_key".into(),
        });
    }
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daemon_app_transport_stores_serial() {
        let shell = Arc::new(ShellBridge::new());
        let t = DaemonAppTransport::new("10.0.0.1:5555", shell);
        assert_eq!(t.serial, "10.0.0.1:5555");
    }

    #[test]
    fn parse_pair_response_accepts_valid_payload_and_rejects_errors() {
        let ok = serde_json::json!({
            "status": "ok",
            "device_id": "23049PCD8I",
            "device_name": "POCO F5",
            "model": "23049PCD8I",
            "public_key": "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE1234"
        });
        let info = parse_pair_response(ok).unwrap();
        assert_eq!(info.device_id, "23049PCD8I");
        assert_eq!(info.model.as_deref(), Some("23049PCD8I"));

        let err = parse_pair_response(serde_json::json!({"status": "error", "reason": "denied"}));
        assert!(err.is_err());
    }
}
