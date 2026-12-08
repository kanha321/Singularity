use async_trait::async_trait;
use singularity_protocol::RemoteInputStatus;
use crate::error::Result;

/// Host desktop input capture/forwarding port (Wayland/X11 -> Android UHID).
#[async_trait]
pub trait HostInputPort: Send + Sync {
    async fn set_enabled(&self, _enabled: bool) -> Result<RemoteInputStatus> {
        Ok(RemoteInputStatus::default())
    }

    async fn toggle(&self) -> Result<RemoteInputStatus> {
        Ok(RemoteInputStatus::default())
    }

    async fn status(&self) -> RemoteInputStatus {
        RemoteInputStatus::default()
    }
}

/// Default no-op input port for offline unit tests and headless runs.
#[derive(Debug, Default)]
pub struct NoopInputPort;

impl HostInputPort for NoopInputPort {}
