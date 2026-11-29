use tokio::sync::mpsc::UnboundedSender;
use singularity_protocol::{AppAuthOutcome, AppAuthRequest, AuthProgressEvent};
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::features::biometric::state::BiometricState;

pub async fn handle_authenticate(
    reason: &str,
    timeout_secs: u32,
    progress_tx: UnboundedSender<AuthProgressEvent>,
    state: &mut BiometricState,
    device: &DeviceBridge,
) -> Result<AppAuthOutcome> {
    let app = device.app()?;
    let outcome = app
        .authenticate(
            AppAuthRequest { reason: reason.to_string(), timeout_secs },
            progress_tx,
        )
        .await?;
    state.record_result(outcome.success);
    Ok(outcome)
}

pub async fn handle_cancel(device: &DeviceBridge) -> Result<()> {
    device.app()?.cancel_auth().await
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::sync::Arc;
    use crate::bridge::{AppBridge, AppTransport, DeviceInfo, ShellBridge};
    use singularity_protocol::{DevicePairingInfo, InboundAppSync, OutboundAppSync};

    struct FakeAuthTransport { approve: bool }

    #[async_trait]
    impl AppTransport for FakeAuthTransport {
        async fn authenticate(
            &self,
            _req: AppAuthRequest,
            tx: UnboundedSender<AuthProgressEvent>,
        ) -> Result<AppAuthOutcome> {
            let _ = tx.send(AuthProgressEvent::Ready { device_name: Some("Phone".into()) });
            Ok(AppAuthOutcome { success: self.approve, failed_attempts: if self.approve { 0 } else { 1 }, reason: None })
        }
        async fn pair_device(&self) -> Result<DevicePairingInfo> {
            Ok(DevicePairingInfo { device_id: "d".into(), device_name: "n".into(), model: None, public_key: "pk".into() })
        }
        async fn cancel_auth(&self) -> Result<()> { Ok(()) }
        async fn set_find_ring(&self, _r: bool) -> Result<()> { Ok(()) }
        async fn exchange_session_sync(&self, _o: OutboundAppSync) -> Result<InboundAppSync> { Ok(InboundAppSync::default()) }
        async fn send_feature_message(&self, _f: &str, _a: &str, _p: serde_json::Value) -> Result<()> { Ok(()) }
        async fn request_feature(&self, _f: &str, _a: &str, p: serde_json::Value) -> Result<serde_json::Value> { Ok(p) }
    }

    #[tokio::test]
    async fn handle_authenticate_requires_app_bridge_and_records_outcome() {
        let mut state = BiometricState::new();
        let info = DeviceInfo { serial: "test".into(), model: "test".into(), android_version: "16".into() };

        let no_app = DeviceBridge::unrooted(info.clone(), Arc::new(ShellBridge::new()), None);
        let (tx1, _rx1) = tokio::sync::mpsc::unbounded_channel();
        assert!(handle_authenticate("sudo", 5, tx1, &mut state, &no_app).await.is_err());

        let app = Arc::new(AppBridge::with_transport(Arc::new(FakeAuthTransport { approve: true })));
        let app_dev = DeviceBridge::unrooted(info, Arc::new(ShellBridge::new()), Some(app));
        let (tx2, mut rx2) = tokio::sync::mpsc::unbounded_channel();
        let outcome = handle_authenticate("sudo", 5, tx2, &mut state, &app_dev).await.unwrap();
        assert!(outcome.success);
        assert_eq!(state.successful_auth_count, 1);
        assert!(matches!(rx2.recv().await, Some(AuthProgressEvent::Ready { .. })));
    }
}
