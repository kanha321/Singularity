use async_trait::async_trait;
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::event::DeviceEvent;
use crate::feature::{
    CommandResponse, DisconnectTier, Feature, FeatureCommand, FeatureContext, FeatureRequirements,
    FeatureState, FeatureStatus, PauseReason, RequirementLevel,
};
use crate::host::HostBridge;

/// Pluggable desktop-to-phone mouse and keyboard forwarding feature.
#[derive(Default)]
pub struct InputFeature {
    connected: bool,
}

impl InputFeature {
    pub fn new() -> Self { Self { connected: false } }
}

#[async_trait]
impl Feature for InputFeature {
    fn id(&self) -> &'static str { "input" }
    fn name(&self) -> &'static str { "Remote Input" }

    fn requirements(&self) -> FeatureRequirements {
        FeatureRequirements {
            root: RequirementLevel::Optional,
            shell: RequirementLevel::Required,
            app: RequirementLevel::Optional,
        }
    }

    fn status(&self) -> FeatureStatus {
        let state = if self.connected { FeatureState::Active } else { FeatureState::Inactive };
        FeatureStatus { id: self.id().into(), name: self.name().into(), state }
    }

    fn disconnect_tier(&self) -> DisconnectTier { DisconnectTier::Urgent }

    async fn requires_fast_heartbeat(&self, host: &HostBridge) -> bool {
        host.input().status().await.active
    }

    async fn on_connected(&mut self, _device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        self.connected = true;
        Ok(())
    }

    async fn on_paused(&mut self, _reason: PauseReason, host: &HostBridge) -> Result<()> {
        self.connected = false;
        let _ = host.input().set_enabled(false).await;
        Ok(())
    }

    async fn on_resumed(&mut self, _device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        self.connected = true;
        Ok(())
    }

    async fn on_disconnected(&mut self, host: &HostBridge) -> Result<()> {
        self.connected = false;
        let _ = host.input().set_enabled(false).await;
        Ok(())
    }

    async fn on_event(&mut self, _event: &DeviceEvent, _ctx: &FeatureContext<'_>) -> Result<()> { Ok(()) }

    async fn on_command(&mut self, cmd: &FeatureCommand, ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
        match cmd.action.as_str() {
            "set" => {
                let Some(enabled) = cmd.payload.get("enabled").and_then(|v| v.as_bool()) else {
                    return Ok(CommandResponse::Err("Missing boolean 'enabled' field".into()));
                };
                let status = ctx.host.input().set_enabled(enabled).await?;
                Ok(CommandResponse::Ok(serde_json::to_value(status)?))
            }
            "toggle" => {
                let status = ctx.host.input().toggle().await?;
                Ok(CommandResponse::Ok(serde_json::to_value(status)?))
            }
            "status" => {
                let status = ctx.host.input().status().await;
                Ok(CommandResponse::Ok(serde_json::to_value(status)?))
            }
            _ => Ok(CommandResponse::Unsupported),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::sync::Mutex;
    use singularity_protocol::RemoteInputStatus;
    use crate::host::HostInputPort;

    struct FakeInputPort {
        active: Mutex<bool>,
        calls: Mutex<Vec<bool>>,
    }

    #[async_trait]
    impl HostInputPort for FakeInputPort {
        async fn set_enabled(&self, enabled: bool) -> Result<RemoteInputStatus> {
            *self.active.lock().await = enabled;
            self.calls.lock().await.push(enabled);
            Ok(RemoteInputStatus { active: enabled, connected: true, hid_ready: true })
        }

        async fn toggle(&self) -> Result<RemoteInputStatus> {
            let next = !*self.active.lock().await;
            self.set_enabled(next).await
        }

        async fn status(&self) -> RemoteInputStatus {
            RemoteInputStatus { active: *self.active.lock().await, connected: true, hid_ready: true }
        }
    }

    #[tokio::test]
    async fn input_feature_dispatches_commands_and_disables_on_disconnect() {
        let port = Arc::new(FakeInputPort { active: Mutex::new(false), calls: Mutex::new(Vec::new()) });
        let host = HostBridge::noop().with_input(port.clone());
        let ctx = FeatureContext::new(None, &host);
        let mut feat = InputFeature::new();

        let dev = DeviceBridge::unrooted(
            crate::bridge::DeviceInfo { serial: "s".into(), model: "m".into(), android_version: "16".into() },
            Arc::new(crate::bridge::ShellBridge::new()),
            None,
        );
        feat.on_connected(&dev, &host).await.unwrap();
        assert_eq!(feat.status().state, FeatureState::Active);

        let toggled = feat.on_command(
            &FeatureCommand { target_feature: "input".into(), action: "toggle".into(), payload: serde_json::Value::Null },
            &ctx,
        ).await.unwrap();
        assert!(matches!(toggled, CommandResponse::Ok(v) if v["active"] == true));

        feat.on_disconnected(&host).await.unwrap();
        assert_eq!(feat.status().state, FeatureState::Inactive);
        assert_eq!(port.calls.lock().await.as_slice(), &[true, false]);
    }
}
