use async_trait::async_trait;
use singularity_protocol::AudioRouteCommand;
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::event::DeviceEvent;
use crate::feature::{
    CommandResponse, DisconnectTier, Feature, FeatureCommand, FeatureContext, FeatureRequirements,
    FeatureState, FeatureStatus, PauseReason, RequirementLevel,
};
use crate::host::HostBridge;

pub struct AudioFeature {
    connected: bool,
}

impl AudioFeature {
    pub fn new() -> Self { Self { connected: false } }
}

impl Default for AudioFeature {
    fn default() -> Self { Self::new() }
}

#[async_trait]
impl Feature for AudioFeature {
    fn id(&self) -> &'static str { "audio" }
    fn name(&self) -> &'static str { "Audio Convergence" }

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
        host.audio().active_phone_sink().await.is_some()
    }

    async fn on_connected(&mut self, _device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        self.connected = true;
        Ok(())
    }

    async fn on_paused(&mut self, reason: PauseReason, host: &HostBridge) -> Result<()> {
        if reason == PauseReason::TransientLinkLoss {
            self.connected = false;
            let _ = host.audio().stop_stream().await;
        }
        Ok(())
    }

    async fn on_resumed(&mut self, _device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        self.connected = true;
        Ok(())
    }

    async fn on_disconnected(&mut self, host: &HostBridge) -> Result<()> {
        self.connected = false;
        let _ = host.audio().stop_stream().await;
        Ok(())
    }

    async fn on_event(&mut self, _event: &DeviceEvent, _ctx: &FeatureContext<'_>) -> Result<()> { Ok(()) }

    async fn on_command(&mut self, cmd: &FeatureCommand, ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
        match cmd.action.as_str() {
            "route_command" => {
                let route_cmd: AudioRouteCommand = serde_json::from_value(cmd.payload.clone())?;
                if let Some(low) = route_cmd.low_latency {
                    ctx.host.audio().set_low_latency(low).await?;
                }
                match route_cmd.action.as_str() {
                    "set_volume" => if let (Some(s), Some(v)) = (route_cmd.target_sink.as_deref(), route_cmd.volume) {
                        ctx.host.audio().set_volume(s, v).await?;
                    },
                    "set_mute" => if let (Some(s), Some(m)) = (route_cmd.target_sink.as_deref(), route_cmd.mute) {
                        ctx.host.audio().set_mute(s, m).await?;
                    },
                    "set_route" => {
                        let serial = ctx.device.map(|d| d.info.serial.as_str()).unwrap_or("");
                        if matches!(route_cmd.target_sink.as_deref(), Some("phone") | None) {
                            if let Some(dev) = ctx.device { let _ = dev.shell().cleanup_audio_server().await; }
                        }
                        ctx.host.audio().set_route(serial, route_cmd.target_sink.as_deref()).await?;
                    }
                    "start_laptop_stream" => ctx.host.audio().start_laptop_stream().await?,
                    _ => {}
                }
                Ok(CommandResponse::Ok(serde_json::json!({ "ok": true })))
            }
            "stop" => {
                ctx.host.audio().stop_stream().await?;
                if let Some(dev) = ctx.device { let _ = dev.shell().cleanup_audio_server().await; }
                Ok(CommandResponse::Ok(serde_json::json!({ "stopped": true })))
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
    use crate::bridge::{DeviceInfo, ShellBridge};
    use crate::host::HostAudioPort;

    struct FakeAudio { routes: Mutex<Vec<Option<String>>> }

    #[async_trait]
    impl HostAudioPort for FakeAudio {
        async fn set_route(&self, _s: &str, target: Option<&str>) -> Result<()> {
            self.routes.lock().await.push(target.map(str::to_string));
            Ok(())
        }
    }

    #[tokio::test]
    async fn audio_feature_routes_commands_without_os_coupling() {
        let mut feature = AudioFeature::default();
        let port = Arc::new(FakeAudio { routes: Mutex::new(Vec::new()) });
        let host = HostBridge::noop().with_audio(port.clone());
        let info = DeviceInfo { serial: "s".into(), model: "m".into(), android_version: "16".into() };
        let device = DeviceBridge::unrooted(info, Arc::new(ShellBridge::new()), None);

        feature.on_connected(&device, &host).await.unwrap();
        let ctx = FeatureContext::new(Some(&device), &host);
        let cmd = AudioRouteCommand { action: "set_route".into(), target_sink: Some("hdmi_out".into()), laptop_to_phone: false, volume: None, mute: None, low_latency: None };
        feature.on_command(&FeatureCommand {
            target_feature: "audio".into(), action: "route_command".into(), payload: serde_json::to_value(cmd).unwrap(),
        }, &ctx).await.unwrap();
        assert_eq!(port.routes.lock().await.as_slice(), &[Some("hdmi_out".into())]);
    }
}
