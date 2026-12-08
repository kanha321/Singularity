use async_trait::async_trait;
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::event::DeviceEvent;
use crate::feature::{
    CommandResponse, Feature, FeatureCommand, FeatureContext, FeatureRequirements, FeatureState,
    FeatureStatus, PauseReason, RequirementLevel,
};
use crate::host::HostBridge;

pub struct FindFeature {
    connected: bool,
    ringing: bool,
}

impl FindFeature {
    pub fn new() -> Self { Self { connected: false, ringing: false } }
}

impl Default for FindFeature {
    fn default() -> Self { Self::new() }
}

#[async_trait]
impl Feature for FindFeature {
    fn id(&self) -> &'static str { "find" }
    fn name(&self) -> &'static str { "Find My Phone" }

    fn requirements(&self) -> FeatureRequirements {
        FeatureRequirements {
            root: RequirementLevel::Optional,
            shell: RequirementLevel::Optional,
            app: RequirementLevel::Required,
        }
    }

    fn status(&self) -> FeatureStatus {
        let state = if self.connected { FeatureState::Active } else { FeatureState::Inactive };
        FeatureStatus { id: self.id().into(), name: self.name().into(), state }
    }

    async fn on_connected(&mut self, device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        self.connected = device.has_app();
        self.ringing = false;
        Ok(())
    }

    async fn on_paused(&mut self, reason: PauseReason, _host: &HostBridge) -> Result<()> {
        if reason == PauseReason::TransientLinkLoss { self.connected = false; }
        Ok(())
    }

    async fn on_resumed(&mut self, device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        self.connected = device.has_app();
        Ok(())
    }

    async fn on_disconnected(&mut self, _host: &HostBridge) -> Result<()> {
        self.connected = false;
        self.ringing = false;
        Ok(())
    }

    async fn on_event(&mut self, event: &DeviceEvent, _ctx: &FeatureContext<'_>) -> Result<()> {
        if let DeviceEvent::FeatureEvent { feature, event: kind, payload } = event {
            if feature == "find" && kind == "ring_state" {
                self.ringing = payload.get("ringing").and_then(|v| v.as_bool()).unwrap_or(false);
            }
        }
        Ok(())
    }

    async fn on_command(&mut self, cmd: &FeatureCommand, ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
        let ring = match cmd.action.as_str() {
            "ring" => cmd.payload.get("ring").and_then(|v| v.as_bool()).unwrap_or(true),
            "stop" => false,
            _ => return Ok(CommandResponse::Unsupported),
        };
        if let Some(dev) = ctx.device {
            if let Ok(app) = dev.app() {
                app.set_find_ring(ring).await?;
            }
        }
        self.ringing = ring;
        let (title, body, critical) = if ring {
            ("🔔 Finding Android Device", "Phone siren active at 100% volume overriding DND.\nRun 'singularity find --stop' when found.", true)
        } else {
            ("🔕 Phone Siren Stopped", "Original audio volume and ringer mode restored.", false)
        };
        let _ = ctx.host.notifier().notify_alert(title, body, critical).await;
        Ok(CommandResponse::Ok(serde_json::json!({ "ringing": ring })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::sync::Mutex;
    use crate::bridge::{AppBridge, AppTransport, DeviceInfo, ShellBridge};
    use crate::host::HostNotifierPort;
    use singularity_protocol::{AppAuthOutcome, AppAuthRequest, AuthProgressEvent, DevicePairingInfo, InboundAppSync, OutboundAppSync};

    struct FakeApp { rings: Mutex<Vec<bool>> }

    #[async_trait]
    impl AppTransport for FakeApp {
        async fn authenticate(&self, _r: AppAuthRequest, _tx: tokio::sync::mpsc::UnboundedSender<AuthProgressEvent>) -> Result<AppAuthOutcome> {
            Ok(AppAuthOutcome { success: true, failed_attempts: 0, reason: None })
        }
        async fn pair_device(&self) -> Result<DevicePairingInfo> {
            Ok(DevicePairingInfo { device_id: "d".into(), device_name: "n".into(), model: None, public_key: "pk".into() })
        }
        async fn cancel_auth(&self) -> Result<()> { Ok(()) }
        async fn set_find_ring(&self, ring: bool) -> Result<()> { self.rings.lock().await.push(ring); Ok(()) }
        async fn exchange_session_sync(&self, _o: OutboundAppSync) -> Result<InboundAppSync> { Ok(InboundAppSync::default()) }
        async fn send_feature_message(&self, _f: &str, _a: &str, _p: serde_json::Value) -> Result<()> { Ok(()) }
        async fn request_feature(&self, _f: &str, _a: &str, p: serde_json::Value) -> Result<serde_json::Value> { Ok(p) }
    }

    struct FakeNotifier { alerts: Mutex<Vec<bool>> }

    #[async_trait]
    impl HostNotifierPort for FakeNotifier {
        async fn notify_alert(&self, _t: &str, _b: &str, critical: bool) -> Result<()> {
            self.alerts.lock().await.push(critical);
            Ok(())
        }
    }

    #[tokio::test]
    async fn find_feature_rings_via_app_bridge_and_notifies_host() {
        let mut feature = FindFeature::default();
        let app_t = Arc::new(FakeApp { rings: Mutex::new(Vec::new()) });
        let notif = Arc::new(FakeNotifier { alerts: Mutex::new(Vec::new()) });
        let info = DeviceInfo { serial: "s".into(), model: "m".into(), android_version: "16".into() };
        let device = DeviceBridge::unrooted(info, Arc::new(ShellBridge::new()), Some(Arc::new(AppBridge::with_transport(app_t.clone()))));
        let host = HostBridge::noop().with_notifier(notif.clone());

        feature.on_connected(&device, &host).await.unwrap();
        let ctx = FeatureContext::new(Some(&device), &host);
        feature.on_command(&FeatureCommand { target_feature: "find".into(), action: "ring".into(), payload: serde_json::json!({ "ring": true }) }, &ctx).await.unwrap();
        feature.on_command(&FeatureCommand { target_feature: "find".into(), action: "stop".into(), payload: serde_json::Value::Null }, &ctx).await.unwrap();

        assert_eq!(app_t.rings.lock().await.as_slice(), &[true, false]);
        assert_eq!(notif.alerts.lock().await.as_slice(), &[true, false]);
    }
}
