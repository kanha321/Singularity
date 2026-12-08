use async_trait::async_trait;
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::event::DeviceEvent;
use crate::feature::{
    CommandResponse, DisconnectTier, Feature, FeatureCommand, FeatureContext, FeatureRequirements,
    FeatureState, FeatureStatus, PauseReason, RequirementLevel,
};
use crate::host::HostBridge;

pub struct SessionPowerFeature {
    connected: bool,
}

impl SessionPowerFeature {
    pub fn new() -> Self { Self { connected: false } }
}

impl Default for SessionPowerFeature {
    fn default() -> Self { Self::new() }
}

#[async_trait]
impl Feature for SessionPowerFeature {
    fn id(&self) -> &'static str { "session_power" }
    fn name(&self) -> &'static str { "Session & Power Control" }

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

    fn disconnect_tier(&self) -> DisconnectTier { DisconnectTier::Urgent }

    async fn on_connected(&mut self, device: &DeviceBridge, host: &HostBridge) -> Result<()> {
        self.connected = device.has_app();
        let _ = host.locker().set_keep_awake(true).await;
        Ok(())
    }

    async fn on_paused(&mut self, _reason: PauseReason, host: &HostBridge) -> Result<()> {
        self.connected = false;
        let _ = host.locker().set_keep_awake(false).await;
        Ok(())
    }

    async fn on_resumed(&mut self, device: &DeviceBridge, host: &HostBridge) -> Result<()> {
        self.connected = device.has_app();
        let _ = host.locker().set_keep_awake(true).await;
        Ok(())
    }

    async fn on_disconnected(&mut self, host: &HostBridge) -> Result<()> {
        self.connected = false;
        let _ = host.locker().set_keep_awake(false).await;
        Ok(())
    }

    async fn on_event(&mut self, _event: &DeviceEvent, _ctx: &FeatureContext<'_>) -> Result<()> { Ok(()) }

    async fn on_command(&mut self, cmd: &FeatureCommand, ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
        let locker = ctx.host.locker();
        match cmd.action.as_str() {
            "lock" => locker.lock().await?,
            "unlock" => locker.unlock().await?,
            "logout" => locker.logout().await?,
            "reboot" => locker.reboot().await?,
            "shutdown" => locker.shutdown().await?,
            "suspend" => locker.suspend().await?,
            "hibernate" => locker.hibernate().await?,
            _ => return Ok(CommandResponse::Unsupported),
        }
        Ok(CommandResponse::Ok(serde_json::json!({ "action": cmd.action })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::sync::Mutex;
    use crate::host::HostLockerPort;

    struct FakeLocker { calls: Mutex<Vec<&'static str>> }

    #[async_trait]
    impl HostLockerPort for FakeLocker {
        async fn lock(&self) -> Result<()> { self.calls.lock().await.push("lock"); Ok(()) }
        async fn unlock(&self) -> Result<()> { self.calls.lock().await.push("unlock"); Ok(()) }
        async fn suspend(&self) -> Result<()> { self.calls.lock().await.push("suspend"); Ok(()) }
    }

    #[tokio::test]
    async fn session_power_feature_delegates_through_host_locker_port() {
        let mut feature = SessionPowerFeature::default();
        let port = Arc::new(FakeLocker { calls: Mutex::new(Vec::new()) });
        let host = HostBridge::noop().with_locker(port.clone());
        let ctx = FeatureContext::new(None, &host);

        for action in ["lock", "unlock", "suspend"] {
            feature.on_command(&FeatureCommand {
                target_feature: "session_power".into(), action: action.into(), payload: serde_json::Value::Null,
            }, &ctx).await.unwrap();
        }
        assert_eq!(port.calls.lock().await.as_slice(), &["lock", "unlock", "suspend"]);
    }
}
