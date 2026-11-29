pub mod transport;
pub use self::transport::AppTransport;

use async_trait::async_trait;
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;
use singularity_protocol::{
    AppAuthOutcome, AppAuthRequest, AuthProgressEvent, DevicePairingInfo, InboundAppSync,
    OutboundAppSync,
};
use crate::bridge::Bridge;
use crate::error::{CoreError, Result};

/// Specialized bridge for UID 10xxx (Android companion app) transport.
pub struct AppBridge {
    is_active: AtomicBool,
    transport: Option<Arc<dyn AppTransport>>,
}

impl AppBridge {
    pub fn new() -> Self { Self { is_active: AtomicBool::new(true), transport: None } }

    pub fn with_transport(transport: Arc<dyn AppTransport>) -> Self {
        Self { is_active: AtomicBool::new(true), transport: Some(transport) }
    }

    fn ensure_active(&self) -> Result<()> {
        if !self.is_active.load(Ordering::Relaxed) {
            return Err(CoreError::BridgeFailure { bridge: self.name(), message: "Bridge is shut down".into() });
        }
        Ok(())
    }

    /// Triggers biometric verification via the Android companion app with streaming progress.
    pub async fn authenticate(
        &self,
        req: AppAuthRequest,
        progress_tx: UnboundedSender<AuthProgressEvent>,
    ) -> Result<AppAuthOutcome> {
        self.ensure_active()?;
        if let Some(transport) = &self.transport {
            return transport.authenticate(req, progress_tx).await;
        }
        Ok(AppAuthOutcome { success: true, failed_attempts: 0, reason: None })
    }

    /// Fetches the companion device's identity and current hardware Keystore public key.
    pub async fn pair_device(&self) -> Result<DevicePairingInfo> {
        self.ensure_active()?;
        if let Some(transport) = &self.transport {
            return transport.pair_device().await;
        }
        Ok(DevicePairingInfo {
            device_id: "mock".into(),
            device_name: "Mock Phone".into(),
            model: Some("Mock".into()),
            public_key: String::new(),
        })
    }

    /// Cancels an active biometric prompt on the Android device.
    pub async fn cancel_auth(&self) -> Result<()> {
        self.ensure_active()?;
        if let Some(transport) = &self.transport { return transport.cancel_auth().await; }
        Ok(())
    }

    /// Triggers or stops the Find My Device alarm siren on the companion app.
    pub async fn set_find_ring(&self, ring: bool) -> Result<()> {
        self.ensure_active()?;
        if let Some(transport) = &self.transport { return transport.set_find_ring(ring).await; }
        Ok(())
    }

    /// Exchanges typed session, notification, media, audio, and camera sync state.
    pub async fn exchange_session_sync(&self, outbound: OutboundAppSync) -> Result<InboundAppSync> {
        self.ensure_active()?;
        if let Some(transport) = &self.transport { return transport.exchange_session_sync(outbound).await; }
        Ok(InboundAppSync::default())
    }

    /// Dispatches a typed feature-scoped message to the companion app.
    pub async fn send_feature_payload<T: Serialize>(&self, feature: &str, action: &str, payload: &T) -> Result<()> {
        self.ensure_active()?;
        let val = serde_json::to_value(payload)?;
        if let Some(transport) = &self.transport { return transport.send_feature_message(feature, action, val).await; }
        Ok(())
    }

    /// Dispatches a typed feature-scoped request and decodes its typed response.
    pub async fn request_feature_payload<T: Serialize, R: DeserializeOwned>(&self, feature: &str, action: &str, payload: &T) -> Result<R> {
        self.ensure_active()?;
        let val = serde_json::to_value(payload)?;
        let raw = if let Some(transport) = &self.transport {
            transport.request_feature(feature, action, val).await?
        } else {
            serde_json::Value::Null
        };
        Ok(serde_json::from_value(raw)?)
    }
}

impl Default for AppBridge { fn default() -> Self { Self::new() } }

#[async_trait]
impl Bridge for AppBridge {
    fn name(&self) -> &'static str { "AppBridge" }
    async fn is_healthy(&self) -> bool { self.is_active.load(Ordering::Relaxed) }
    async fn shutdown(&self) -> Result<()> {
        self.is_active.store(false, Ordering::Relaxed);
        tracing::info!(target: "app_bridge", "AppBridge gracefully shut down");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use tokio::sync::Mutex;

    #[derive(Serialize, Deserialize, Debug, PartialEq)]
    struct DummyPayload { value: u32 }

    struct FakeTransport { rings: Mutex<Vec<bool>>, messages: Mutex<Vec<(String, String)>> }

    #[async_trait]
    impl AppTransport for FakeTransport {
        async fn authenticate(&self, _req: AppAuthRequest, tx: UnboundedSender<AuthProgressEvent>) -> Result<AppAuthOutcome> {
            let _ = tx.send(AuthProgressEvent::Ready { device_name: Some("POCO".into()) });
            Ok(AppAuthOutcome { success: true, failed_attempts: 0, reason: None })
        }
        async fn pair_device(&self) -> Result<DevicePairingInfo> {
            Ok(DevicePairingInfo { device_id: "POCO".into(), device_name: "POCO F5".into(), model: Some("POCO".into()), public_key: "pk".into() })
        }
        async fn cancel_auth(&self) -> Result<()> { Ok(()) }
        async fn set_find_ring(&self, ring: bool) -> Result<()> { self.rings.lock().await.push(ring); Ok(()) }
        async fn exchange_session_sync(&self, _o: OutboundAppSync) -> Result<InboundAppSync> {
            Ok(InboundAppSync { unlock: true, ..Default::default() })
        }
        async fn send_feature_message(&self, f: &str, a: &str, _p: serde_json::Value) -> Result<()> {
            self.messages.lock().await.push((f.into(), a.into()));
            Ok(())
        }
        async fn request_feature(&self, _f: &str, _a: &str, payload: serde_json::Value) -> Result<serde_json::Value> {
            Ok(payload)
        }
    }

    #[tokio::test]
    async fn app_bridge_lifecycle_and_typed_transport_dispatch() {
        let transport = Arc::new(FakeTransport { rings: Mutex::new(Vec::new()), messages: Mutex::new(Vec::new()) });
        let bridge = AppBridge::with_transport(transport.clone());

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let outcome = bridge.authenticate(AppAuthRequest { reason: "sudo".into(), timeout_secs: 10 }, tx).await.unwrap();
        assert!(outcome.success);
        assert!(matches!(rx.recv().await, Some(AuthProgressEvent::Ready { .. })));

        bridge.set_find_ring(true).await.unwrap();
        bridge.send_feature_payload("battery", "limit", &DummyPayload { value: 80 }).await.unwrap();
        let echoed: DummyPayload = bridge.request_feature_payload("battery", "echo", &DummyPayload { value: 42 }).await.unwrap();
        assert_eq!(echoed, DummyPayload { value: 42 });
        assert_eq!(transport.rings.lock().await.as_slice(), &[true]);
        assert_eq!(transport.messages.lock().await.as_slice(), &[("battery".into(), "limit".into())]);

        bridge.shutdown().await.unwrap();
        assert!(bridge.set_find_ring(false).await.is_err());
    }
}
