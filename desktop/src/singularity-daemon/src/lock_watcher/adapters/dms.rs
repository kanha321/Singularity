use std::sync::Arc;
use async_trait::async_trait;
use tokio::process::Command;
use tokio::sync::Notify;
use crate::display::DisplayServerKind;
use crate::error::Result;
use super::super::adapter::ShellAdapter;
use super::helpers::{binary_exists, logind_lock_session, logind_unlock_session, process_running};
use super::screensaver::spawn_screensaver_signal_listener;

const DISPLAYS: &[DisplayServerKind] = &[DisplayServerKind::Wayland];

/// Shell adapter for DankMaterialShell (`dms ipc`).
pub struct DmsAdapter;

#[async_trait]
impl ShellAdapter for DmsAdapter {
    fn name(&self) -> &'static str {
        "dms"
    }

    fn supported_displays(&self) -> &'static [DisplayServerKind] {
        DISPLAYS
    }

    fn priority(&self) -> u8 {
        100
    }

    async fn is_available(&self) -> bool {
        binary_exists("dms").await && process_running("dms").await
    }

    async fn is_locked(&self) -> bool {
        if let Ok(out) = Command::new("dms").args(["ipc", "call", "lock", "isLocked"]).output().await {
            if out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "true" {
                return true;
            }
        }
        if let Ok(out) = Command::new("dms").args(["ipc", "call", "lock", "status"]).output().await {
            let s = String::from_utf8_lossy(&out.stdout);
            return out.status.success()
                && ["sessionLockSecure\":true", "sessionLockLocked\":true", "shouldLock\":true"]
                    .iter()
                    .any(|k| s.contains(k));
        }
        false
    }

    async fn lock(&self) -> Result<()> {
        let _ = Command::new("dms").args(["ipc", "call", "lock", "lock"]).status().await;
        logind_lock_session().await;
        Ok(())
    }

    async fn unlock(&self) -> Result<()> {
        let _ = Command::new("dms").args(["ipc", "call", "lock", "unlock"]).status().await;
        logind_unlock_session().await;
        Ok(())
    }

    async fn inhibit_idle(&self) -> Result<()> {
        let _ = Command::new("dms").args(["ipc", "call", "inhibit", "enable"]).status().await;
        Ok(())
    }

    async fn uninhibit_idle(&self) -> Result<()> {
        let _ = Command::new("dms").args(["ipc", "call", "inhibit", "disable"]).status().await;
        Ok(())
    }

    fn start_event_listener(&self, notify: Arc<Notify>) -> Option<tokio::task::JoinHandle<()>> {
        spawn_screensaver_signal_listener(notify)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dms_adapter_declares_wayland_high_priority() {
        let adapter = DmsAdapter;
        assert_eq!(adapter.name(), "dms");
        assert_eq!(adapter.supported_displays(), &[DisplayServerKind::Wayland]);
        assert_eq!(adapter.priority(), 100);
    }
}
