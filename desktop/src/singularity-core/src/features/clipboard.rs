pub mod config;
pub mod handler;
pub mod ring_buffer;
pub mod state;

pub use self::config::ClipboardConfig;
pub use self::handler::compute_hash;
pub use self::ring_buffer::EchoRingBuffer;
pub use self::state::ClipboardState;

use async_trait::async_trait;
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::event::DeviceEvent;
use crate::feature::{
    CommandResponse, Feature, FeatureCommand, FeatureContext, FeatureRequirements, FeatureState,
    FeatureStatus, RequirementLevel,
};
use crate::host::HostBridge;

pub struct ClipboardFeature {
    config: ClipboardConfig,
    state: ClipboardState,
}

impl ClipboardFeature {
    pub fn new(config: ClipboardConfig) -> Self { Self { config, state: ClipboardState::new() } }
}

impl Default for ClipboardFeature {
    fn default() -> Self { Self::new(ClipboardConfig::default()) }
}

#[async_trait]
impl Feature for ClipboardFeature {
    fn id(&self) -> &'static str { "clipboard" }
    fn name(&self) -> &'static str { "Universal Clipboard" }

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
        self.state = ClipboardState::new();
        Ok(())
    }

    async fn on_disconnected(&mut self, host: &HostBridge) -> Result<()> {
        self.state = ClipboardState::new();
        let _ = host.clipboard().on_session_disconnected().await;
        Ok(())
    }

    async fn on_event(&mut self, event: &DeviceEvent, ctx: &FeatureContext<'_>) -> Result<()> {
        match event {
            DeviceEvent::ClipboardChanged { text, sequence: _ }
            | DeviceEvent::OtpReceived { code: text, sender: _ } => {
                handler::handle_remote_clip(text, &self.config, &mut self.state, ctx.host).await?;
            }
            _ => {}
        }
        Ok(())
    }

    async fn on_command(&mut self, cmd: &FeatureCommand, ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
        match cmd.action.as_str() {
            "set_clipboard" => {
                if let Some(text) = cmd.payload.as_str().or_else(|| cmd.payload.get("text").and_then(|v| v.as_str())) {
                    handler::handle_push_to_device(text, &self.config, &mut self.state, ctx.device, ctx.host).await?;
                    return Ok(CommandResponse::Ok(serde_json::json!({ "success": true })));
                }
                Ok(CommandResponse::Err("Missing clipboard text".into()))
            }
            "pause" => { self.state.is_paused = true; Ok(CommandResponse::Ok(serde_json::json!({ "paused": true }))) }
            "resume" => { self.state.is_paused = false; Ok(CommandResponse::Ok(serde_json::json!({ "paused": false }))) }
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
    async fn clipboard_feature_status_and_lifecycle() {
        let mut feature = ClipboardFeature::default();
        assert_eq!(feature.id(), "clipboard");
        assert_eq!(feature.status().state, FeatureState::Active);

        let info = DeviceInfo { serial: "test".into(), model: "test".into(), android_version: "16".into() };
        let device = DeviceBridge::unrooted(info, Arc::new(ShellBridge::new()), None);
        let host = HostBridge::noop();
        let ctx = FeatureContext::new(Some(&device), &host);

        feature.on_connected(&device, &host).await.unwrap();
        feature.on_event(&DeviceEvent::ClipboardChanged { text: "hello".into(), sequence: 1 }, &ctx).await.unwrap();
        assert_eq!(feature.state.clips_synced, 1);
        feature.on_event(&DeviceEvent::OtpReceived { code: "582910".into(), sender: "GitHub".into() }, &ctx).await.unwrap();
        assert_eq!(feature.state.clips_synced, 2);
        feature.on_disconnected(&host).await.unwrap();
    }
}
