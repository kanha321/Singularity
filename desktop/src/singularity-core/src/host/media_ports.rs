use async_trait::async_trait;
use singularity_protocol::{
    ActiveAudioRouteInfo, AudioSinkInfo, CameraConfig, CameraLens, CameraStatus,
    DiscoveredCamera, MediaAction, MediaState,
};
use crate::error::Result;

/// Host audio routing and streaming port (e.g., PipeWire / PulseAudio).
#[async_trait]
pub trait HostAudioPort: Send + Sync {
    async fn query_sinks(&self) -> Vec<AudioSinkInfo> { Vec::new() }
    async fn active_route(&self, _phone_media: Option<&MediaState>) -> Option<ActiveAudioRouteInfo> { None }
    async fn active_phone_sink(&self) -> Option<String> { None }
    async fn ensure_healthy(&self, _serial: &str) -> Result<()> { Ok(()) }
    async fn set_volume(&self, _sink: &str, _volume: u32) -> Result<()> { Ok(()) }
    async fn set_mute(&self, _sink: &str, _mute: bool) -> Result<()> { Ok(()) }
    async fn set_route(&self, _serial: &str, _target_sink: Option<&str>) -> Result<()> { Ok(()) }
    async fn start_laptop_stream(&self) -> Result<()> { Ok(()) }
    async fn set_low_latency(&self, _low_latency: bool) -> Result<()> { Ok(()) }
    async fn stop_stream(&self) -> Result<()> { Ok(()) }
}

/// Host virtual webcam and virtual mic port (e.g., v4l2loopback + scrcpy).
#[async_trait]
pub trait HostCameraPort: Send + Sync {
    async fn start(
        &self,
        _serial: &str,
        config: Option<CameraConfig>,
        _discovered: &[DiscoveredCamera],
    ) -> Result<CameraStatus> {
        Ok(CameraStatus { active: true, lens: config.unwrap_or_default().lens, ..Default::default() })
    }
    async fn stop(&self) -> Result<()> { Ok(()) }
    async fn switch_lens(
        &self,
        _serial: &str,
        lens: CameraLens,
        _discovered: &[DiscoveredCamera],
    ) -> Result<CameraStatus> {
        Ok(CameraStatus { lens, ..Default::default() })
    }
    async fn set_zoom(&self, _zoom: f32) -> Result<()> { Ok(()) }
    async fn set_torch_state(&self, _enabled: bool) -> Result<()> { Ok(()) }
    async fn status(&self) -> CameraStatus { CameraStatus::default() }
    async fn is_streaming(&self) -> bool { false }
}

/// Host phone filesystem mount port (e.g., rootless madbfs / FUSE).
#[async_trait]
pub trait HostStoragePort: Send + Sync {
    async fn mount(&self, _serial: &str, remote_path: Option<String>, _has_root: bool) -> Result<String> {
        Ok(if remote_path.as_deref() == Some("/") { "/mnt/root".into() } else { "/mnt/phone".into() })
    }
    async fn unmount(&self) -> Result<()> { Ok(()) }
    async fn auto_mount(&self, _serial: &str, _has_root: bool) -> Result<bool> { Ok(false) }
}

/// Host media control and MPRIS telemetry port.
#[async_trait]
pub trait HostMediaPort: Send + Sync {
    async fn active_media_state(&self, _file_server_port: u16) -> Option<MediaState> { None }
    async fn execute_media_action(&self, _action: &MediaAction) -> Result<()> { Ok(()) }
    async fn update_phone_media(&self, _state: Option<MediaState>) -> Result<()> { Ok(()) }
    async fn pop_phone_action(&self) -> Option<MediaAction> { None }
}

/// Default no-op host adapter for offline unit tests and disabled subsystems.
#[derive(Debug, Default)]
pub struct NoopMediaPorts;

impl HostAudioPort for NoopMediaPorts {}
impl HostCameraPort for NoopMediaPorts {}
impl HostStoragePort for NoopMediaPorts {}
impl HostMediaPort for NoopMediaPorts {}
