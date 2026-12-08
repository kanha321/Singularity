use std::path::PathBuf;
use clap::Parser;
use serde::{Deserialize, Serialize};
use singularity_protocol::constants::default_ipc_socket_path;
use crate::constants::DEFAULT_RECONNECT_SECS;

#[derive(Parser, Debug, Clone, Serialize, Deserialize)]
#[command(name = "singularity-daemon", about = "Singularity Convergence Daemon")]
pub struct DaemonConfig {
    /// Target Android device ADB TCP address (or "auto" for dynamic discovery)
    #[arg(long, default_value = "auto")]
    pub adb_address: String,

    /// Path to UNIX domain socket for IPC
    #[arg(long)]
    pub socket_path: Option<PathBuf>,

    /// Reconnection interval in seconds
    #[arg(long, default_value_t = DEFAULT_RECONNECT_SECS)]
    pub reconnect_interval_secs: u64,

    /// Force daemon to simulate a non-rooted device (leaves phone root untouched)
    #[arg(long, env = "SINGULARITY_SIMULATE_NON_ROOT")]
    pub simulate_non_root: bool,

    /// Enable automatic transparent FUSE storage mounting
    #[arg(long, default_value_t = true)]
    pub auto_mount: bool,

    /// Display server backend override ("auto", "wayland", or "x11")
    #[arg(long, env = "SINGULARITY_DISPLAY")]
    pub display: Option<String>,

    /// Shell / locker adapter override (e.g., "caelestia", "dms", "hyprlock", "x11", "logind")
    #[arg(long, env = "SINGULARITY_SHELL")]
    pub shell: Option<String>,

    /// Disable passive `/dev/input` listener for `Super + Alt + Esc` when a WM keybind triggers CLI instead
    #[arg(long, env = "SINGULARITY_NO_EVDEV_HOTKEY")]
    pub no_evdev_hotkey: bool,
}

impl DaemonConfig {
    pub fn resolved_socket_path(&self) -> PathBuf {
        self.socket_path.clone().unwrap_or_else(default_ipc_socket_path)
    }
}

impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            adb_address: "auto".into(),
            socket_path: None,
            reconnect_interval_secs: DEFAULT_RECONNECT_SECS,
            simulate_non_root: false,
            auto_mount: true,
            display: None,
            shell: None,
            no_evdev_hotkey: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_has_correct_target_and_root_simulation_disabled() {
        let config = DaemonConfig::default();
        assert_eq!(config.adb_address, "auto");
        assert_eq!(config.reconnect_interval_secs, 5);
        assert!(!config.simulate_non_root);
        assert!(config.display.is_none());
        assert!(config.shell.is_none());
        assert!(config.resolved_socket_path().to_str().unwrap().contains("singularity.sock"));
    }

    #[test]
    fn simulate_non_root_flag_can_be_enabled() {
        let config = DaemonConfig { simulate_non_root: true, ..Default::default() };
        assert!(config.simulate_non_root);
    }

    #[test]
    fn display_and_shell_overrides_can_be_configured() {
        let config = DaemonConfig {
            display: Some("x11".into()),
            shell: Some("x11_locker".into()),
            ..Default::default()
        };
        assert_eq!(config.display.as_deref(), Some("x11"));
        assert_eq!(config.shell.as_deref(), Some("x11_locker"));
    }
}
