use singularity_protocol::{CameraConfig, CameraLens, CommandResponse, FeatureCommand};
use crate::error::Result;
use crate::feature::FeatureContext;
use super::state::CameraState;

pub struct CameraCommandHandler<'a> {
    state: &'a CameraState,
}

impl<'a> CameraCommandHandler<'a> {
    pub fn new(state: &'a CameraState) -> Self { Self { state } }

    pub async fn handle(&self, command: &FeatureCommand, ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
        match command.action.as_str() {
            "start" => {
                let device = ctx.require_device()?;
                let cfg = command.payload.get("config").and_then(|v| serde_json::from_value::<CameraConfig>(v.clone()).ok());
                let discovered = device.shell().probe_cameras().await.unwrap_or_default();
                let _ = device.shell().kill_camera_stream().await;
                let status = ctx.host.camera().start(&device.info.serial, cfg, &discovered).await?;
                self.state.set_active(status.active);
                self.state.set_lens(status.lens);
                Ok(CommandResponse::Ok(serde_json::to_value(status)?))
            }
            "stop" => {
                ctx.host.camera().stop().await?;
                if let Some(dev) = ctx.device { let _ = dev.shell().kill_camera_stream().await; }
                self.state.set_active(false);
                self.state.set_torch(false);
                Ok(CommandResponse::Ok(serde_json::json!({ "stopped": true })))
            }
            "torch" => {
                let enabled = command.payload.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
                ctx.host.camera().set_torch_state(enabled).await?;
                if let Some(dev) = ctx.device {
                    if let Ok(root) = dev.root() { let _ = root.set_torch(enabled).await; }
                }
                self.state.set_torch(enabled);
                Ok(CommandResponse::Ok(serde_json::json!({ "torch": enabled })))
            }
            "zoom" => {
                let level = command.payload.get("zoom").and_then(|v| v.as_f64()).map(|f| f as f32).unwrap_or(1.0);
                let applied = self.state.set_zoom(level);
                ctx.host.camera().set_zoom(applied).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "zoom": applied })))
            }
            "lens" => {
                let lens: CameraLens = command.payload.get("lens")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or(CameraLens::Main);
                self.state.set_lens(lens);
                if let Some(dev) = ctx.device {
                    let discovered = dev.shell().probe_cameras().await.unwrap_or_default();
                    let status = ctx.host.camera().switch_lens(&dev.info.serial, lens, &discovered).await?;
                    return Ok(CommandResponse::Ok(serde_json::to_value(status)?));
                }
                Ok(CommandResponse::Ok(serde_json::to_value(ctx.host.camera().status().await)?))
            }
            "status" => Ok(CommandResponse::Ok(serde_json::to_value(ctx.host.camera().status().await)?)),
            _ => Ok(CommandResponse::Unsupported),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use crate::bridge::{DeviceBridge, DeviceInfo, RootBridge, ShellBridge};
    use crate::host::HostBridge;

    #[tokio::test]
    async fn handle_start_stop_and_torch_route_through_bridges() {
        let state = CameraState::new();
        let handler = CameraCommandHandler::new(&state);
        let info = DeviceInfo { serial: "s".into(), model: "m".into(), android_version: "16".into() };
        let device = DeviceBridge::new(info, Some(Arc::new(RootBridge::new())), Arc::new(ShellBridge::new()), None);
        let host = HostBridge::noop();
        let ctx = FeatureContext::new(Some(&device), &host);

        let resp = handler.handle(&FeatureCommand {
            target_feature: "camera".into(), action: "start".into(), payload: serde_json::Value::Null,
        }, &ctx).await.unwrap();
        assert!(matches!(resp, CommandResponse::Ok(_)));
        assert!(state.is_active());

        handler.handle(&FeatureCommand {
            target_feature: "camera".into(), action: "torch".into(), payload: serde_json::json!({ "enabled": true }),
        }, &ctx).await.unwrap();
        assert!(state.to_status().torch);

        handler.handle(&FeatureCommand {
            target_feature: "camera".into(), action: "stop".into(), payload: serde_json::Value::Null,
        }, &ctx).await.unwrap();
        assert!(!state.is_active());
    }
}
