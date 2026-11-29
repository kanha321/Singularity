mod commands;

use async_trait::async_trait;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use crate::bridge::Bridge;
use crate::error::{CoreError, Result};

const TORCH_LED_SYSFS: &str = "/sys/class/leds/led:torch_0/brightness";
const BATTERY_CHARGE_SYSFS: &str = "/sys/class/power_supply/battery/charging_enabled";

#[async_trait]
pub trait RootCommandRunner: Send + Sync {
    async fn exec_su(&self, command: &str) -> Result<String>;
}

/// Specialized bridge for UID 0 (Root / KernelSU) operations.
/// Raw `exec_su` and sysfs primitives are sealed inside this module.
pub struct RootBridge {
    is_active: AtomicBool,
    runner: Option<Arc<dyn RootCommandRunner>>,
}

impl RootBridge {
    pub fn new() -> Self {
        Self { is_active: AtomicBool::new(true), runner: None }
    }

    pub fn with_runner(runner: Arc<dyn RootCommandRunner>) -> Self {
        Self { is_active: AtomicBool::new(true), runner: Some(runner) }
    }

    async fn exec_su(&self, command: &str) -> Result<String> {
        if !self.is_active.load(Ordering::Relaxed) {
            return Err(CoreError::BridgeFailure { bridge: self.name(), message: "Bridge is shut down".into() });
        }
        if let Some(runner) = &self.runner {
            return runner.exec_su(command).await;
        }
        tracing::debug!(target: "root_bridge", command, "Executing privileged root command (mock)");
        Ok(String::new())
    }

    async fn write_sysfs(&self, path: &str, value: &str) -> Result<()> {
        let cmd = format!("echo '{}' > '{}' 2>/dev/null || true", value.replace('\'', "'\\''"), path);
        self.exec_su(&cmd).await?;
        Ok(())
    }

    /// Probes whether UID 0 execution succeeds on the target device.
    pub async fn check_root_available(&self) -> Result<bool> {
        if !self.is_active.load(Ordering::Relaxed) {
            return Ok(false);
        }
        if self.runner.is_none() {
            return Ok(true);
        }
        match self.exec_su("id").await {
            Ok(out) => Ok(out.contains("uid=0")),
            Err(_) => Ok(false),
        }
    }

    /// Remounts system partitions (/ /product /vendor) as read-write or read-only.
    pub async fn remount_system(&self, rw: bool) -> Result<()> {
        let mode = if rw { "rw" } else { "ro" };
        let cmd = format!(
            "mount -o remount,{0} / && mount -o remount,{0} /product 2>/dev/null; mount -o remount,{0} /vendor 2>/dev/null",
            mode
        );
        self.exec_su(&cmd).await?;
        Ok(())
    }

    /// Toggles the hardware rear LED flash/torch brightness.
    pub async fn set_torch(&self, enabled: bool) -> Result<()> {
        self.write_sysfs(TORCH_LED_SYSFS, if enabled { "255" } else { "0" }).await
    }

    /// Resets the Android cameraserver daemon after a wedged video stream.
    pub async fn reset_camera_server(&self) -> Result<()> {
        self.exec_su("killall -9 cameraserver 2>/dev/null || true").await?;
        Ok(())
    }

    /// Enables or disables kernel battery charging via sysfs.
    pub async fn set_charge_limit(&self, charging_enabled: bool) -> Result<()> {
        self.write_sysfs(BATTERY_CHARGE_SYSFS, if charging_enabled { "1" } else { "0" }).await
    }

    /// Starts the elevated UID 0 `madbfs-server` on `port` for root filesystem mounting.
    pub async fn start_root_storage_server(&self, port: u16) -> Result<()> {
        self.exec_su(&commands::start_root_port_script(port)).await?;
        Ok(())
    }

    /// Stops the elevated `madbfs-server` bound to `port`.
    pub async fn stop_root_storage_server(&self, port: u16) -> Result<()> {
        self.exec_su(&commands::stop_root_port_script(port)).await?;
        Ok(())
    }
}

impl Default for RootBridge {
    fn default() -> Self { Self::new() }
}

#[async_trait]
impl Bridge for RootBridge {
    fn name(&self) -> &'static str { "RootBridge" }
    async fn is_healthy(&self) -> bool { self.is_active.load(Ordering::Relaxed) }
    async fn shutdown(&self) -> Result<()> {
        self.is_active.store(false, Ordering::Relaxed);
        tracing::info!(target: "root_bridge", "RootBridge gracefully shut down");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::Mutex;

    struct RecordingRunner {
        commands: Mutex<Vec<String>>,
        output: String,
    }

    #[async_trait]
    impl RootCommandRunner for RecordingRunner {
        async fn exec_su(&self, command: &str) -> Result<String> {
            self.commands.lock().await.push(command.to_string());
            Ok(self.output.clone())
        }
    }

    #[tokio::test]
    async fn root_bridge_verifies_active_state_for_operations() {
        let bridge = RootBridge::new();
        assert_eq!(bridge.name(), "RootBridge");
        assert!(bridge.is_healthy().await);
        assert!(bridge.remount_system(false).await.is_ok());

        bridge.shutdown().await.unwrap();
        assert!(!bridge.is_healthy().await);
        assert!(bridge.remount_system(true).await.is_err());
        assert!(!bridge.check_root_available().await.unwrap());
    }

    #[tokio::test]
    async fn check_root_available_detects_uid_zero() {
        let rooted = RootBridge::with_runner(Arc::new(RecordingRunner {
            commands: Mutex::new(Vec::new()),
            output: "uid=0(root) gid=0(root)".into(),
        }));
        assert!(rooted.check_root_available().await.unwrap());

        let unrooted = RootBridge::with_runner(Arc::new(RecordingRunner {
            commands: Mutex::new(Vec::new()),
            output: "uid=2000(shell)".into(),
        }));
        assert!(!unrooted.check_root_available().await.unwrap());
    }

    #[tokio::test]
    async fn semantic_root_methods_format_expected_commands() {
        let runner = Arc::new(RecordingRunner {
            commands: Mutex::new(Vec::new()),
            output: String::new(),
        });
        let bridge = RootBridge::with_runner(runner.clone());

        bridge.set_torch(true).await.unwrap();
        bridge.remount_system(true).await.unwrap();
        bridge.reset_camera_server().await.unwrap();
        bridge.set_charge_limit(false).await.unwrap();

        let cmds = runner.commands.lock().await;
        assert!(cmds[0].contains("255") && cmds[0].contains("led:torch_0"));
        assert!(cmds[1].contains("mount -o remount,rw"));
        assert!(cmds[2].contains("killall -9 cameraserver"));
        assert!(cmds[3].contains("'0'") && cmds[3].contains("charging_enabled"));
    }

    #[tokio::test]
    async fn start_and_stop_root_storage_server_format_expected_commands() {
        let runner = Arc::new(RecordingRunner {
            commands: Mutex::new(Vec::new()),
            output: String::new(),
        });
        let bridge = RootBridge::with_runner(runner.clone());

        bridge.start_root_storage_server(23238).await.unwrap();
        bridge.stop_root_storage_server(23238).await.unwrap();

        let cmds = runner.commands.lock().await;
        assert_eq!(cmds.len(), 2);
        assert!(cmds[0].contains("madbfs-root-server") && cmds[0].contains("--port 23238"));
        assert!(cmds[0].contains("5AC6"));
        assert!(cmds[1].contains("madbfs-root-23238.pid"));
    }
}
