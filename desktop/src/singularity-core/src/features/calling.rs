pub mod config;
pub mod handler;
pub mod state;

pub use self::config::CallingConfig;
pub use self::state::CallingState;

use async_trait::async_trait;
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::event::DeviceEvent;
use crate::feature::{
    CommandResponse, Feature, FeatureCommand, FeatureContext, FeatureRequirements, FeatureState,
    FeatureStatus, RequirementLevel,
};
use crate::host::HostBridge;

pub struct CallingFeature {
    config: CallingConfig,
    state: CallingState,
}

impl CallingFeature {
    pub fn new(config: CallingConfig) -> Self { Self { config, state: CallingState::new() } }
}

impl Default for CallingFeature {
    fn default() -> Self { Self::new(CallingConfig::default()) }
}

#[async_trait]
impl Feature for CallingFeature {
    fn id(&self) -> &'static str { "calling" }
    fn name(&self) -> &'static str { "Desktop Calling" }

    fn requirements(&self) -> FeatureRequirements {
        FeatureRequirements {
            root: RequirementLevel::Optional,
            shell: RequirementLevel::Required,
            app: RequirementLevel::Optional,
        }
    }

    fn status(&self) -> FeatureStatus {
        FeatureStatus {
            id: self.id().into(),
            name: self.name().into(),
            state: if self.config.enabled { FeatureState::Active } else { FeatureState::Inactive },
        }
    }

    async fn on_connected(&mut self, _device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        self.state = CallingState::new();
        Ok(())
    }

    async fn on_disconnected(&mut self, _host: &HostBridge) -> Result<()> {
        self.state = CallingState::new();
        Ok(())
    }

    async fn on_event(&mut self, event: &DeviceEvent, _ctx: &FeatureContext<'_>) -> Result<()> {
        match event {
            DeviceEvent::IncomingCall { caller, .. } => self.state.set_ringing(caller.clone()),
            DeviceEvent::CallStateChanged { state } if state == "IDLE" => self.state.set_idle(),
            DeviceEvent::CallStateChanged { state } if state == "OFFHOOK" => self.state.set_active(),
            _ => {}
        }
        Ok(())
    }

    async fn on_command(&mut self, cmd: &FeatureCommand, ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
        let device = ctx.require_device()?;
        match cmd.action.as_str() {
            "accept_call" => {
                handler::handle_accept_call(&mut self.state, device).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "success": true })))
            }
            "end_call" => {
                handler::handle_end_call(&mut self.state, device).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "success": true })))
            }
            _ => Ok(CommandResponse::Unsupported),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use crate::bridge::{DeviceInfo, ShellBridge};

    #[tokio::test]
    async fn calling_feature_lifecycle_and_incoming_call() {
        let mut feature = CallingFeature::default();
        let info = DeviceInfo { serial: "s".into(), model: "m".into(), android_version: "16".into() };
        let device = DeviceBridge::unrooted(info, Arc::new(ShellBridge::new()), None);
        let host = HostBridge::noop();
        let ctx = FeatureContext::new(Some(&device), &host);

        feature.on_connected(&device, &host).await.unwrap();
        feature.on_event(&DeviceEvent::IncomingCall { caller: "Alice".into(), number: "123".into() }, &ctx).await.unwrap();
        assert_eq!(feature.state.active_caller.as_deref(), Some("Alice"));

        feature.on_command(&FeatureCommand {
            target_feature: "calling".into(), action: "accept_call".into(), payload: serde_json::Value::Null,
        }, &ctx).await.unwrap();
        assert!(feature.state.is_in_call);
    }
}
