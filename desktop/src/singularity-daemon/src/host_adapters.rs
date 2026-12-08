pub mod desktop_adapters;
pub mod input_adapter;
pub mod media_adapters;
pub mod monitor_adapter;
pub mod storage_media_adapters;
pub mod terminal_adapter;

use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;
use singularity_core::HostBridge;
use singularity_protocol::AudioSinkInfo;
use crate::audio::AudioWorker;
use crate::camera::CameraSupervisor;
use crate::clipboard::ClipboardSyncState;
use crate::display::DisplayBackend;
use crate::lock_watcher::adapter::ShellAdapter;
use crate::lock_watcher::media_sync::MediaSynchronizer;
use crate::transport::{AdbTunnel, SharedDeviceBridge};

use self::desktop_adapters::{
    DaemonClipboardAdapter, DaemonLauncherAdapter, DaemonLockerAdapter, DaemonNotifierAdapter,
};
use self::input_adapter::DaemonInputAdapter;
use self::media_adapters::{DaemonAudioAdapter, DaemonCameraAdapter};
use self::monitor_adapter::DaemonMonitorAdapter;
use self::storage_media_adapters::{DaemonMediaAdapter, DaemonStorageAdapter};
use self::terminal_adapter::DaemonTerminalAdapter;

#[allow(clippy::too_many_arguments)]
pub fn build_host_bridge(
    device_bridge: SharedDeviceBridge,
    clip_sync: Arc<ClipboardSyncState>,
    display: Arc<dyn DisplayBackend>,
    locker: Arc<dyn ShellAdapter>,
    camera: CameraSupervisor,
    audio_worker: Arc<Mutex<AudioWorker>>,
    cached_sinks: Arc<Mutex<Vec<AudioSinkInfo>>>,
    active_mounts: Arc<Mutex<Vec<PathBuf>>>,
    storage_tunnel: Arc<Mutex<Option<AdbTunnel>>>,
    auto_mount_enabled: bool,
    media_sync: Arc<Mutex<MediaSynchronizer>>,
    terminal_mgr: Arc<crate::terminal::TerminalManager>,
    input_mgr: Arc<crate::input::InputManager>,
) -> Arc<HostBridge> {
    let bridge = HostBridge::noop()
        .with_clipboard(Arc::new(DaemonClipboardAdapter { clip_sync, display }))
        .with_locker(Arc::new(DaemonLockerAdapter { adapter: locker }))
        .with_launcher(Arc::new(DaemonLauncherAdapter))
        .with_notifier(Arc::new(DaemonNotifierAdapter))
        .with_audio(Arc::new(DaemonAudioAdapter { worker: audio_worker, cached_sinks }))
        .with_camera(Arc::new(DaemonCameraAdapter { supervisor: camera }))
        .with_storage(Arc::new(DaemonStorageAdapter { device_bridge, active_mounts, storage_tunnel, auto_mount_enabled }))
        .with_media(Arc::new(DaemonMediaAdapter { media_sync }))
        .with_input(Arc::new(DaemonInputAdapter { manager: input_mgr }))
        .with_monitor(Arc::new(DaemonMonitorAdapter { sampler: crate::system_monitor::MonitorSampler::new() }))
        .with_terminal(Arc::new(DaemonTerminalAdapter { manager: terminal_mgr }));
    Arc::new(bridge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::backend::test_support::FakeDisplayBackend;
    use crate::display::DisplayServerKind;
    use crate::lock_watcher::adapters::logind::LogindAdapter;

    #[tokio::test]
    async fn build_host_bridge_constructs_all_adapters() {
        let clip_sync = Arc::new(ClipboardSyncState::new());
        let display: Arc<dyn DisplayBackend> = Arc::new(FakeDisplayBackend::new(DisplayServerKind::X11));
        let bridge = build_host_bridge(
            crate::transport::new_shared_device_bridge(),
            clip_sync,
            Arc::clone(&display),
            Arc::new(LogindAdapter::new(Arc::clone(&display))),
            CameraSupervisor::new(),
            Arc::new(Mutex::new(AudioWorker::new())),
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(Mutex::new(None)),
            false,
            Arc::new(Mutex::new(MediaSynchronizer::noop())),
            crate::terminal::TerminalManager::new(),
            crate::input::InputManager::new(
                crate::scrcpy_control::ScrcpyControlHub::new(),
                Arc::clone(&display),
                false,
            ),
        );
        assert!(bridge.notifier().active_notifications().await.is_empty());
    }
}
