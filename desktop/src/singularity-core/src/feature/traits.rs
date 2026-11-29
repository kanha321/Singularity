use async_trait::async_trait;
pub use singularity_protocol::{
    CommandResponse, FeatureCommand, FeatureRequirements, FeatureState, FeatureStatus,
    RequirementLevel,
};
use crate::bridge::DeviceBridge;
use crate::error::{CoreError, Result};
use crate::event::DeviceEvent;
use crate::host::HostBridge;

/// Execution context passed to pluggable features, enforcing the two-sided abstraction barrier.
pub struct FeatureContext<'a> {
    pub device: Option<&'a DeviceBridge>,
    pub host: &'a HostBridge,
}

impl<'a> FeatureContext<'a> {
    pub fn new(device: Option<&'a DeviceBridge>, host: &'a HostBridge) -> Self {
        Self { device, host }
    }

    pub fn require_device(&self) -> Result<&'a DeviceBridge> {
        self.device.ok_or(CoreError::BridgeUnavailable("DeviceBridge"))
    }
}

/// The unified trait implemented by every pluggable Singularity feature.
#[async_trait]
pub trait Feature: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;

    fn requirements(&self) -> FeatureRequirements {
        FeatureRequirements {
            root: RequirementLevel::Optional,
            shell: RequirementLevel::Required,
            app: RequirementLevel::Optional,
        }
    }

    /// Controls whether this feature appears in `singularity status`.
    fn show_in_status(&self) -> bool { true }

    fn status(&self) -> FeatureStatus;
    async fn on_connected(&mut self, device: &DeviceBridge, host: &HostBridge) -> Result<()>;
    async fn on_disconnected(&mut self, host: &HostBridge) -> Result<()>;
    async fn on_event(&mut self, event: &DeviceEvent, ctx: &FeatureContext<'_>) -> Result<()>;

    async fn on_command(
        &mut self,
        _cmd: &FeatureCommand,
        _ctx: &FeatureContext<'_>,
    ) -> Result<CommandResponse> {
        Ok(CommandResponse::Unsupported)
    }
}
