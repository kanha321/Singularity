use std::sync::Arc;
use crate::host::desktop_ports::{
    HostClipboardPort, HostLauncherPort, HostLockerPort, HostNotifierPort, NoopDesktopPorts,
};
use crate::host::media_ports::{
    HostAudioPort, HostCameraPort, HostMediaPort, HostStoragePort, NoopMediaPorts,
};
use crate::host::input_port::{HostInputPort, NoopInputPort};
use crate::host::monitor_port::{HostMonitorPort, NoopMonitorPort};
use crate::host::terminal_port::{HostTerminalPort, NoopTerminalPort};

/// Composite host OS abstraction bridge isolating features from Linux system APIs.
#[derive(Clone)]
pub struct HostBridge {
    clipboard: Arc<dyn HostClipboardPort>,
    locker: Arc<dyn HostLockerPort>,
    launcher: Arc<dyn HostLauncherPort>,
    notifier: Arc<dyn HostNotifierPort>,
    audio: Arc<dyn HostAudioPort>,
    camera: Arc<dyn HostCameraPort>,
    storage: Arc<dyn HostStoragePort>,
    media: Arc<dyn HostMediaPort>,
    input: Arc<dyn HostInputPort>,
    monitor: Arc<dyn HostMonitorPort>,
    terminal: Arc<dyn HostTerminalPort>,
}

impl HostBridge {
    /// Creates a no-op HostBridge suitable for offline unit testing.
    pub fn noop() -> Self {
        let desktop = Arc::new(NoopDesktopPorts);
        let media_ports = Arc::new(NoopMediaPorts);
        Self {
            clipboard: desktop.clone(),
            locker: desktop.clone(),
            launcher: desktop.clone(),
            notifier: desktop,
            audio: media_ports.clone(),
            camera: media_ports.clone(),
            storage: media_ports.clone(),
            media: media_ports,
            input: Arc::new(NoopInputPort),
            monitor: Arc::new(NoopMonitorPort),
            terminal: Arc::new(NoopTerminalPort),
        }
    }

    pub fn with_clipboard(mut self, port: Arc<dyn HostClipboardPort>) -> Self { self.clipboard = port; self }
    pub fn with_locker(mut self, port: Arc<dyn HostLockerPort>) -> Self { self.locker = port; self }
    pub fn with_launcher(mut self, port: Arc<dyn HostLauncherPort>) -> Self { self.launcher = port; self }
    pub fn with_notifier(mut self, port: Arc<dyn HostNotifierPort>) -> Self { self.notifier = port; self }
    pub fn with_audio(mut self, port: Arc<dyn HostAudioPort>) -> Self { self.audio = port; self }
    pub fn with_camera(mut self, port: Arc<dyn HostCameraPort>) -> Self { self.camera = port; self }
    pub fn with_storage(mut self, port: Arc<dyn HostStoragePort>) -> Self { self.storage = port; self }
    pub fn with_media(mut self, port: Arc<dyn HostMediaPort>) -> Self { self.media = port; self }
    pub fn with_input(mut self, port: Arc<dyn HostInputPort>) -> Self { self.input = port; self }
    pub fn with_monitor(mut self, port: Arc<dyn HostMonitorPort>) -> Self { self.monitor = port; self }
    pub fn with_terminal(mut self, port: Arc<dyn HostTerminalPort>) -> Self { self.terminal = port; self }

    pub fn clipboard(&self) -> &Arc<dyn HostClipboardPort> { &self.clipboard }
    pub fn locker(&self) -> &Arc<dyn HostLockerPort> { &self.locker }
    pub fn launcher(&self) -> &Arc<dyn HostLauncherPort> { &self.launcher }
    pub fn notifier(&self) -> &Arc<dyn HostNotifierPort> { &self.notifier }
    pub fn audio(&self) -> &Arc<dyn HostAudioPort> { &self.audio }
    pub fn camera(&self) -> &Arc<dyn HostCameraPort> { &self.camera }
    pub fn storage(&self) -> &Arc<dyn HostStoragePort> { &self.storage }
    pub fn media(&self) -> &Arc<dyn HostMediaPort> { &self.media }
    pub fn input(&self) -> &Arc<dyn HostInputPort> { &self.input }
    pub fn monitor(&self) -> &Arc<dyn HostMonitorPort> { &self.monitor }
    pub fn terminal(&self) -> &Arc<dyn HostTerminalPort> { &self.terminal }
}

impl Default for HostBridge {
    fn default() -> Self { Self::noop() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use tokio::sync::Mutex;

    struct FakeLauncher { urls: Mutex<Vec<String>> }

    #[async_trait]
    impl HostLauncherPort for FakeLauncher {
        async fn open_url(&self, url: &str) -> crate::error::Result<()> {
            self.urls.lock().await.push(url.to_string());
            Ok(())
        }
    }

    #[tokio::test]
    async fn host_bridge_builder_wires_custom_ports_with_noop_defaults() {
        let launcher = Arc::new(FakeLauncher { urls: Mutex::new(Vec::new()) });
        let host = HostBridge::noop().with_launcher(launcher.clone());

        host.launcher().open_url("https://archlinux.org").await.unwrap();
        assert!(!host.locker().is_locked().await);
        assert_eq!(launcher.urls.lock().await.as_slice(), &["https://archlinux.org"]);
    }
}
