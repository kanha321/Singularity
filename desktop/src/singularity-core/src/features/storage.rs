pub mod config;
pub mod handler;
pub mod state;

pub use self::config::StorageConfig;
pub use self::state::StorageState;

use async_trait::async_trait;
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::event::DeviceEvent;
use crate::feature::{
    CommandResponse, DisconnectTier, Feature, FeatureCommand, FeatureContext, FeatureRequirements,
    FeatureState, FeatureStatus, RequirementLevel,
};
use crate::host::HostBridge;

pub struct StorageFeature {
    config: StorageConfig,
    state: StorageState,
}

impl StorageFeature {
    pub fn new(config: StorageConfig) -> Self { Self { config, state: StorageState::new() } }
}

impl Default for StorageFeature {
    fn default() -> Self { Self::new(StorageConfig::default()) }
}

#[async_trait]
impl Feature for StorageFeature {
    fn id(&self) -> &'static str { "storage" }
    fn name(&self) -> &'static str { "Transparent Storage" }

    fn requirements(&self) -> FeatureRequirements {
        FeatureRequirements {
            root: RequirementLevel::Optional,
            shell: RequirementLevel::Required,
            app: RequirementLevel::Optional,
        }
    }

    fn status(&self) -> FeatureStatus {
        let state = if self.config.enabled { FeatureState::Active } else { FeatureState::Inactive };
        FeatureStatus { id: self.id().into(), name: self.name().into(), state }
    }

    fn disconnect_tier(&self) -> DisconnectTier { DisconnectTier::DeferredTeardown }

    async fn on_connected(&mut self, device: &DeviceBridge, host: &HostBridge) -> Result<()> {
        self.state.set_has_root(device.has_root());
        if self.config.auto_mount && host.storage().auto_mount(&device.info.serial, device.has_root()).await? {
            let mount_point = handler::resolve_mount_point(&self.config);
            self.state.set_mounted(mount_point, self.config.remote_path.clone());
        }
        Ok(())
    }

    async fn on_disconnected(&mut self, host: &HostBridge) -> Result<()> {
        let _ = handler::handle_unmount(&mut self.state, host).await;
        self.state.set_has_root(false);
        Ok(())
    }

    async fn on_event(&mut self, event: &DeviceEvent, _ctx: &FeatureContext<'_>) -> Result<()> {
        match event {
            DeviceEvent::StorageMounted { mount_point } => {
                self.state.set_mounted(mount_point.into(), self.config.remote_path.clone());
            }
            DeviceEvent::StorageUnmounted => self.state.set_unmounted(),
            _ => {}
        }
        Ok(())
    }

    async fn on_command(&mut self, cmd: &FeatureCommand, ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
        match cmd.action.as_str() {
            "mount" => {
                let remote = cmd.payload.get("remote_path").and_then(|v| v.as_str()).map(str::to_string);
                let mount_point = handler::handle_mount(remote, &self.config, &mut self.state, ctx).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "mount_point": mount_point })))
            }
            "unmount" => {
                handler::handle_unmount(&mut self.state, ctx.host).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "unmounted": true })))
            }
            "remount" => {
                let rw = cmd.payload.get("read_write").and_then(|v| v.as_bool()).unwrap_or(false);
                let desc = handler::handle_remount(rw, ctx).await?;
                Ok(CommandResponse::Ok(serde_json::json!(desc)))
            }
            _ => Ok(CommandResponse::Unsupported),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use crate::bridge::{DeviceInfo, RootBridge, ShellBridge};

    #[tokio::test]
    async fn storage_feature_lifecycle_and_status() {
        let mut feature = StorageFeature::default();
        assert_eq!(feature.id(), "storage");
        let info = DeviceInfo { serial: "test".into(), model: "Pixel 8".into(), android_version: "16".into() };
        let device = DeviceBridge::new(info, Some(Arc::new(RootBridge::new())), Arc::new(ShellBridge::new()), None);
        let host = HostBridge::noop();
        let ctx = FeatureContext::new(Some(&device), &host);

        feature.on_connected(&device, &host).await.unwrap();
        feature.on_event(&DeviceEvent::StorageMounted { mount_point: "/mnt/phone".into() }, &ctx).await.unwrap();
        assert!(feature.state.is_mounted);
        feature.on_disconnected(&host).await.unwrap();
        assert!(!feature.state.is_mounted);
    }
}
