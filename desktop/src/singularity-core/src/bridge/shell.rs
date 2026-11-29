pub mod camera_parser;
mod commands;
pub mod notification_parser;
pub mod traits;

use async_trait::async_trait;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use singularity_protocol::constants::APP_SERVICE_COMPONENT;
use singularity_protocol::DiscoveredCamera;
use crate::bridge::Bridge;
use crate::error::{CoreError, Result};
pub use self::traits::{ShellClipboardSink, ShellCommandRunner};

/// Specialized bridge for UID 2000 (Shell / ADB) operations.
/// Raw shell commands are encapsulated here so features remain platform-blind.
pub struct ShellBridge {
    is_active: AtomicBool,
    runner: Option<Arc<dyn ShellCommandRunner>>,
    clipboard_sink: Option<Arc<dyn ShellClipboardSink>>,
}

impl ShellBridge {
    pub fn new() -> Self {
        Self { is_active: AtomicBool::new(true), runner: None, clipboard_sink: None }
    }

    pub fn with_runner(runner: Arc<dyn ShellCommandRunner>) -> Self {
        Self { is_active: AtomicBool::new(true), runner: Some(runner), clipboard_sink: None }
    }

    pub fn with_runner_and_clipboard(
        runner: Arc<dyn ShellCommandRunner>,
        clipboard_sink: Arc<dyn ShellClipboardSink>,
    ) -> Self {
        Self { is_active: AtomicBool::new(true), runner: Some(runner), clipboard_sink: Some(clipboard_sink) }
    }

    async fn exec_command(&self, command: &str) -> Result<String> {
        if !self.is_active.load(Ordering::Relaxed) {
            return Err(CoreError::BridgeFailure { bridge: self.name(), message: "Bridge is shut down".into() });
        }
        if let Some(runner) = &self.runner {
            return runner.exec_command(command).await;
        }
        tracing::debug!(target: "shell_bridge", command, "Executing shell command (mock)");
        Ok(String::new())
    }

    /// Verifies that the device shell responds normally.
    pub async fn is_device_ready(&self) -> Result<bool> {
        if !self.is_active.load(Ordering::Relaxed) {
            return Ok(false);
        }
        if self.runner.is_none() {
            return Ok(true);
        }
        Ok(self.exec_command("echo ready").await.map(|o| o.contains("ready")).unwrap_or(false))
    }

    /// Opens a URL on Android, preferring Chrome and falling back to the default browser.
    pub async fn open_url(&self, url: &str) -> Result<()> {
        self.exec_command(&commands::build_open_url_command(url)).await.map(|_| ())
    }

    /// Accepts an incoming cellular call via AOSP telecom CLI.
    pub async fn accept_call(&self) -> Result<()> { self.exec_command("telecom accept-call").await.map(|_| ()) }

    /// Ends the current cellular call via AOSP telecom CLI.
    pub async fn end_call(&self) -> Result<()> { self.exec_command("telecom end-call").await.map(|_| ()) }

    /// Wakes the device display via keyevent.
    pub async fn wake_screen(&self) -> Result<()> { self.exec_command("input keyevent KEYCODE_WAKEUP").await.map(|_| ()) }

    /// Starts the companion AppBridgeService in the foreground.
    pub async fn start_app_service(&self) -> Result<()> {
        self.exec_command(&commands::build_start_service_command(APP_SERVICE_COMPONENT)).await.map(|_| ())
    }

    /// Launches the detached companion DEX bytecode on the device.
    pub async fn launch_companion_dex(&self, dex_path: &str) -> Result<()> {
        self.exec_command(&commands::build_launch_companion_command(dex_path)).await.map(|_| ())
    }

    /// Checks whether a remote file or path exists on the Android device.
    pub async fn check_path_exists(&self, remote_path: &str) -> Result<bool> {
        let out = self.exec_command(&commands::build_exists_command(remote_path)).await?;
        Ok(self.runner.is_none() || out.trim() == "YES")
    }

    /// Queries available device cameras from Android media.camera service.
    pub async fn probe_cameras(&self) -> Result<Vec<DiscoveredCamera>> {
        let out = self.exec_command("dumpsys media.camera").await?;
        Ok(camera_parser::parse_dumpsys_cameras(&out))
    }

    /// Terminates active scrcpy camera capture processes on the phone.
    pub async fn kill_camera_stream(&self) -> Result<()> {
        self.exec_command("pkill -9 -f '[v]ideo_source=camera' || true").await.map(|_| ())
    }

    /// Terminates orphaned scrcpy audio-capture processes on the phone.
    pub async fn cleanup_audio_server(&self) -> Result<()> { self.exec_command(commands::build_cleanup_audio_script()).await.map(|_| ()) }

    /// Terminates orphaned headless clipboard scrcpy-server processes on the phone.
    pub async fn cleanup_clipboard_server(&self) -> Result<()> { self.exec_command(commands::build_cleanup_clipboard_script()).await.map(|_| ()) }

    /// Resolves unredacted `(title, text)` for `key` via `dumpsys notification --noredact`.
    pub async fn read_unredacted_notification(&self, key: &str) -> Result<Option<(String, String)>> {
        if self.runner.is_none() { return Ok(None); }
        let out = self.exec_command("dumpsys notification --noredact").await?;
        Ok(notification_parser::parse_unredacted_notification(&out, key))
    }

    /// Best-effort shell grant of sensitive notification appop and SMS runtime permissions.
    pub async fn grant_notification_permissions(&self, package: &str) -> Result<()> {
        let _ = self.exec_command(&commands::build_grant_notification_permissions_script(package)).await;
        Ok(())
    }

    /// Pushes clipboard text to the Android clipboard highway.
    pub async fn push_clipboard(&self, text: &str) -> Result<()> {
        if !self.is_active.load(Ordering::Relaxed) {
            return Err(CoreError::BridgeFailure { bridge: self.name(), message: "Bridge is shut down".into() });
        }
        if let Some(sink) = &self.clipboard_sink {
            return sink.push_clipboard(text).await;
        }
        tracing::debug!(target: "shell_bridge", len = text.len(), "Pushing clipboard text (mock)");
        Ok(())
    }
}

impl Default for ShellBridge {
    fn default() -> Self { Self::new() }
}

#[async_trait]
impl Bridge for ShellBridge {
    fn name(&self) -> &'static str { "ShellBridge" }
    async fn is_healthy(&self) -> bool { self.is_active.load(Ordering::Relaxed) }
    async fn shutdown(&self) -> Result<()> {
        self.is_active.store(false, Ordering::Relaxed);
        tracing::info!(target: "shell_bridge", "ShellBridge gracefully shut down");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::Mutex;

    struct RecordingShell {
        commands: Mutex<Vec<String>>,
        response: String,
    }

    #[async_trait]
    impl ShellCommandRunner for RecordingShell {
        async fn exec_command(&self, command: &str) -> Result<String> {
            self.commands.lock().await.push(command.to_string());
            Ok(self.response.clone())
        }
    }

    struct RecordingClip {
        pushed: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl ShellClipboardSink for RecordingClip {
        async fn push_clipboard(&self, text: &str) -> Result<()> {
            self.pushed.lock().await.push(text.to_string());
            Ok(())
        }
    }

    #[tokio::test]
    async fn shell_bridge_verifies_active_state_for_commands() {
        let bridge = ShellBridge::new();
        assert_eq!(bridge.name(), "ShellBridge");
        assert!(bridge.open_url("https://example.com").await.is_ok());

        bridge.shutdown().await.unwrap();
        assert!(bridge.open_url("https://example.com").await.is_err());
        assert!(bridge.push_clipboard("abc").await.is_err());
    }

    #[tokio::test]
    async fn shell_bridge_semantic_methods_delegate_to_runner() {
        let runner = Arc::new(RecordingShell {
            commands: Mutex::new(Vec::new()),
            response: "ready".into(),
        });
        let clip = Arc::new(RecordingClip { pushed: Mutex::new(Vec::new()) });
        let bridge = ShellBridge::with_runner_and_clipboard(runner.clone(), clip.clone());

        assert!(bridge.is_device_ready().await.unwrap());
        bridge.accept_call().await.unwrap();
        bridge.end_call().await.unwrap();
        bridge.start_app_service().await.unwrap();
        bridge.kill_camera_stream().await.unwrap();
        bridge.cleanup_clipboard_server().await.unwrap();
        bridge.push_clipboard("hello").await.unwrap();

        let cmds = runner.commands.lock().await;
        assert_eq!(cmds[0], "echo ready");
        assert_eq!(cmds[1], "telecom accept-call");
        assert_eq!(cmds[2], "telecom end-call");
        assert!(cmds[3].contains("AppBridgeService"));
        assert!(cmds[4].contains("ideo_source=camera"));
        assert!(cmds[5].contains("clipboard_autosync=true"));
        assert_eq!(clip.pushed.lock().await.as_slice(), &["hello"]);
    }

    #[tokio::test]
    async fn read_unredacted_notification_and_grant_permissions_delegate_cleanly() {
        let dump = "NotificationRecord(0x1: pkg=sms key=0|sms|1|null|1000: Notification())\nandroid.title=String (HDFC)\nandroid.text=String (OTP 582910)\n";
        let runner = Arc::new(RecordingShell {
            commands: Mutex::new(Vec::new()),
            response: dump.into(),
        });
        let bridge = ShellBridge::with_runner(runner.clone());
        let res = bridge.read_unredacted_notification("0|sms|1|null|1000").await.unwrap();
        assert_eq!(res, Some(("HDFC".into(), "OTP 582910".into())));
        bridge.grant_notification_permissions("com.kanhaji.singularity").await.unwrap();
        let cmds = runner.commands.lock().await;
        assert_eq!(cmds[0], "dumpsys notification --noredact");
        assert!(cmds[1].contains("COMPANION_DEVICE_COMPUTER"));
        assert!(cmds[1].contains("RECEIVE_SENSITIVE_NOTIFICATIONS"));
    }
}
