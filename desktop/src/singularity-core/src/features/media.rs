use async_trait::async_trait;
use singularity_protocol::{MediaAction, MediaState};
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::event::DeviceEvent;
use crate::feature::{
    CommandResponse, Feature, FeatureCommand, FeatureContext, FeatureRequirements, FeatureState,
    FeatureStatus, PauseReason, RequirementLevel,
};
use crate::host::HostBridge;

pub struct MediaFeature {
    connected: bool,
}

impl MediaFeature {
    pub fn new() -> Self { Self { connected: false } }
}

impl Default for MediaFeature {
    fn default() -> Self { Self::new() }
}

#[async_trait]
impl Feature for MediaFeature {
    fn id(&self) -> &'static str { "media" }
    fn name(&self) -> &'static str { "Media Continuity" }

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
        Ok(())
    }

    async fn on_paused(&mut self, reason: PauseReason, host: &HostBridge) -> Result<()> {
        if reason == PauseReason::TransientLinkLoss {
            self.connected = false;
            let _ = host.media().update_phone_media(None).await;
        }
        Ok(())
    }

    async fn on_resumed(&mut self, device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        self.connected = device.has_app();
        Ok(())
    }

    async fn on_disconnected(&mut self, host: &HostBridge) -> Result<()> {
        self.connected = false;
        let _ = host.media().update_phone_media(None).await;
        Ok(())
    }

    async fn on_event(&mut self, _event: &DeviceEvent, _ctx: &FeatureContext<'_>) -> Result<()> { Ok(()) }

    async fn on_command(&mut self, cmd: &FeatureCommand, ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
        match cmd.action.as_str() {
            "execute_action" => {
                let action: MediaAction = serde_json::from_value(cmd.payload.clone())?;
                ctx.host.media().execute_media_action(&action).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "ok": true })))
            }
            "update_phone_media" => {
                let state: Option<MediaState> = serde_json::from_value(cmd.payload.clone())?;
                ctx.host.media().update_phone_media(state).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "ok": true })))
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
    use crate::host::HostMediaPort;

    struct FakeMedia { actions: Mutex<Vec<String>> }

    #[async_trait]
    impl HostMediaPort for FakeMedia {
        async fn execute_media_action(&self, action: &MediaAction) -> Result<()> {
            self.actions.lock().await.push(action.command.clone());
            Ok(())
        }
    }

    #[tokio::test]
    async fn media_feature_forwards_actions_to_host_media_port() {
        let mut feature = MediaFeature::default();
        let port = Arc::new(FakeMedia { actions: Mutex::new(Vec::new()) });
        let host = HostBridge::noop().with_media(port.clone());
        let ctx = FeatureContext::new(None, &host);

        let action = MediaAction { player: "spotify".into(), command: "play_pause".into(), position_ms: None };
        feature.on_command(&FeatureCommand {
            target_feature: "media".into(), action: "execute_action".into(), payload: serde_json::to_value(action).unwrap(),
        }, &ctx).await.unwrap();
        assert_eq!(port.actions.lock().await.as_slice(), &["play_pause"]);
    }
}
