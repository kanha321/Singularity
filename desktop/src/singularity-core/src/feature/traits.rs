use async_trait::async_trait;
pub use singularity_protocol::{
    CommandResponse, DisconnectReason, DisconnectTier, FeatureCommand, FeatureRequirements,
    FeatureState, FeatureStatus, PauseReason, RequirementLevel, SessionPhase,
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

    /// Teardown priority tier. Urgent features release concurrently first before deferred OS teardown.
    fn disconnect_tier(&self) -> DisconnectTier { DisconnectTier::Normal }

    /// Returns true while this feature holds an active real-time stream/grab needing a 500ms heartbeat.
    async fn requires_fast_heartbeat(&self, _host: &HostBridge) -> bool { false }

    fn status(&self) -> FeatureStatus;
    async fn on_connected(&mut self, device: &DeviceBridge, host: &HostBridge) -> Result<()>;

    /// Invoked on transient pause (workstation lock or transient link jitter) without full teardown.
    async fn on_paused(&mut self, _reason: PauseReason, _host: &HostBridge) -> Result<()> { Ok(()) }

    /// Invoked when resuming cleanly from a paused state (e.g., screen unlock or recovered link).
    async fn on_resumed(&mut self, _device: &DeviceBridge, _host: &HostBridge) -> Result<()> { Ok(()) }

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
