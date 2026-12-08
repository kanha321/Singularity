pub mod config;
pub mod handler;
pub mod state;

pub use self::config::BiometricConfig;
pub use self::state::BiometricState;

use async_trait::async_trait;
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::event::DeviceEvent;
use crate::feature::{
    CommandResponse, Feature, FeatureCommand, FeatureContext, FeatureRequirements, FeatureState,
    FeatureStatus, PauseReason, RequirementLevel,
};
use crate::host::HostBridge;

pub struct BiometricFeature {
    config: BiometricConfig,
    state: BiometricState,
}

impl BiometricFeature {
    pub fn new(config: BiometricConfig) -> Self { Self { config, state: BiometricState::new() } }
}

impl Default for BiometricFeature {
    fn default() -> Self { Self::new(BiometricConfig::default()) }
}

#[async_trait]
impl Feature for BiometricFeature {
    fn id(&self) -> &'static str { "biometric" }
    fn name(&self) -> &'static str { "Proximity Biometrics" }

    fn requirements(&self) -> FeatureRequirements {
        FeatureRequirements {
            root: RequirementLevel::Optional,
            shell: RequirementLevel::Optional,
            app: RequirementLevel::Required,
        }
    }

    fn status(&self) -> FeatureStatus {
        let state = if !self.config.enabled {
            FeatureState::Inactive
        } else if self.state.is_available {
            FeatureState::Active
        } else {
            FeatureState::Degraded { reason: "Awaiting AppBridge connection".into() }
        };
        FeatureStatus { id: self.id().into(), name: self.name().into(), state }
    }

    async fn on_connected(&mut self, device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        let available = device.has_app();
        self.state.set_available(available);
        if !available {
            tracing::warn!(target: "biometric_feature", "AppBridge unavailable");
        } else {
            tracing::info!(target: "biometric_feature", "Biometric feature ready");
        }
        Ok(())
    }

    async fn on_paused(&mut self, reason: PauseReason, _host: &HostBridge) -> Result<()> {
        if reason == PauseReason::TransientLinkLoss { self.state.set_available(false); }
        Ok(())
    }

    async fn on_resumed(&mut self, device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        self.state.set_available(device.has_app());
        Ok(())
    }

    async fn on_disconnected(&mut self, _host: &HostBridge) -> Result<()> {
        self.state.reset();
        Ok(())
    }

    async fn on_event(&mut self, _event: &DeviceEvent, _ctx: &FeatureContext<'_>) -> Result<()> { Ok(()) }

    async fn on_command(&mut self, cmd: &FeatureCommand, ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
        let device = ctx.require_device()?;
        match cmd.action.as_str() {
            "authenticate" => {
                let reason = cmd.payload.get("reason").and_then(|v| v.as_str()).unwrap_or("Singularity Security Verification");
                let timeout = cmd.payload.get("timeout_secs").and_then(|v| v.as_u64()).map(|v| v as u32).unwrap_or(self.config.timeout_secs);
                let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
                let out = handler::handle_authenticate(reason, timeout, tx, &mut self.state, device).await?;
                Ok(CommandResponse::Ok(serde_json::json!({
                    "success": out.success, "failed_attempts": out.failed_attempts, "reason": out.reason,
                    "attempts": self.state.total_auth_count,
                })))
            }
            "cancel" => {
                handler::handle_cancel(device).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "cancelled": true })))
            }
            _ => Ok(CommandResponse::Unsupported),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use crate::bridge::{AppBridge, DeviceInfo, ShellBridge};

    #[tokio::test]
    async fn biometric_feature_requires_app_bridge_for_active_status() {
        let mut feature = BiometricFeature::default();
        let host = HostBridge::noop();
        let info = DeviceInfo { serial: "s".into(), model: "m".into(), android_version: "16".into() };

        let no_app = DeviceBridge::new(info.clone(), None, Arc::new(ShellBridge::new()), None);
        feature.on_connected(&no_app, &host).await.unwrap();
        assert!(matches!(feature.status().state, FeatureState::Degraded { .. }));

        let with_app = DeviceBridge::unrooted(info, Arc::new(ShellBridge::new()), Some(Arc::new(AppBridge::new())));
        feature.on_connected(&with_app, &host).await.unwrap();
        assert_eq!(feature.status().state, FeatureState::Active);

        feature.on_disconnected(&host).await.unwrap();
        assert!(matches!(feature.status().state, FeatureState::Degraded { .. }));
    }
}
