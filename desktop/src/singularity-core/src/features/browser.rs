pub mod launcher;

pub use self::launcher::{launch_url_on_device, launch_url_on_host};

use async_trait::async_trait;
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::event::DeviceEvent;
use crate::feature::{
    CommandResponse, Feature, FeatureCommand, FeatureContext, FeatureRequirements, FeatureState,
    FeatureStatus, PauseReason, RequirementLevel,
};
use crate::host::HostBridge;

pub struct BrowserFeature {
    connected: bool,
}

impl BrowserFeature {
    pub fn new() -> Self { Self { connected: false } }
}

impl Default for BrowserFeature {
    fn default() -> Self { Self::new() }
}

#[async_trait]
impl Feature for BrowserFeature {
    fn id(&self) -> &'static str { "browser" }
    fn name(&self) -> &'static str { "Browser Continuity" }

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

    async fn on_connected(&mut self, _device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        self.connected = true;
        Ok(())
    }

    async fn on_paused(&mut self, reason: PauseReason, _host: &HostBridge) -> Result<()> {
        if reason == PauseReason::TransientLinkLoss { self.connected = false; }
        Ok(())
    }

    async fn on_resumed(&mut self, _device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        self.connected = true;
        Ok(())
    }

    async fn on_disconnected(&mut self, _host: &HostBridge) -> Result<()> {
        self.connected = false;
        Ok(())
    }

    async fn on_event(&mut self, _event: &DeviceEvent, _ctx: &FeatureContext<'_>) -> Result<()> { Ok(()) }

    async fn on_command(&mut self, cmd: &FeatureCommand, ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
        let url = cmd.payload.get("url").and_then(|v| v.as_str()).unwrap_or("");
        if url.is_empty() {
            return Ok(CommandResponse::Err("Missing url parameter".into()));
        }
        match cmd.action.as_str() {
            "open_url" => {
                let device = ctx.require_device()?;
                launcher::launch_url_on_device(device, url).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "opened": url })))
            }
            "open_host_url" => {
                launcher::launch_url_on_host(ctx.host, url).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "opened": url })))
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
    async fn browser_feature_opens_url_via_command() {
        let mut feature = BrowserFeature::default();
        let info = DeviceInfo { serial: "s".into(), model: "m".into(), android_version: "16".into() };
        let device = DeviceBridge::unrooted(info, Arc::new(ShellBridge::new()), None);
        let host = HostBridge::noop();
        feature.on_connected(&device, &host).await.unwrap();
        assert_eq!(feature.status().state, FeatureState::Active);

        let ctx = FeatureContext::new(Some(&device), &host);
        let res = feature.on_command(&FeatureCommand {
            target_feature: "browser".into(),
            action: "open_url".into(),
            payload: serde_json::json!({ "url": "https://rust-lang.org" }),
        }, &ctx).await.unwrap();
        assert!(matches!(res, CommandResponse::Ok(_)));
    }
}
