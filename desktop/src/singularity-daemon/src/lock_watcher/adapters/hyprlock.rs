use std::sync::Arc;
use async_trait::async_trait;
use tokio::process::Command;
use crate::display::{DisplayBackend, DisplayServerKind};
use crate::error::Result;
use super::super::adapter::ShellAdapter;
use super::helpers::{binary_exists, logind_lock_session, logind_unlock_session, process_running};
use super::screensaver::ScreenSaverInhibitor;

const DISPLAYS: &[DisplayServerKind] = &[DisplayServerKind::Wayland];

/// Locker adapter for `hyprlock` and Hyprland layer-shell lock surfaces.
pub struct HyprlockAdapter {
    display: Arc<dyn DisplayBackend>,
    screensaver_inhibit: ScreenSaverInhibitor,
}

impl HyprlockAdapter {
    pub fn new(display: Arc<dyn DisplayBackend>) -> Self {
        Self { display, screensaver_inhibit: ScreenSaverInhibitor::new() }
    }
}

#[async_trait]
impl ShellAdapter for HyprlockAdapter {
    fn name(&self) -> &'static str {
        "hyprlock"
    }

    fn supported_displays(&self) -> &'static [DisplayServerKind] {
        DISPLAYS
    }

    fn priority(&self) -> u8 {
        70
    }

    async fn is_available(&self) -> bool {
        binary_exists("hyprlock").await
    }

    async fn is_locked(&self) -> bool {
        if process_running("hyprlock").await {
            return true;
        }
        if let Ok(out) = Command::new("hyprctl").arg("layers").output().await {
            let stdout = String::from_utf8_lossy(&out.stdout);
            if stdout.lines().any(|l| {
                l.contains("namespace: hyprlock")
                    || l.contains("namespace: lockscreen")
                    || l.contains("namespace: ext-session-lock-v1")
            }) {
                return true;
            }
        }
        false
    }

    async fn lock(&self) -> Result<()> {
        logind_lock_session().await;
        if !process_running("hyprlock").await {
            let _ = Command::new("hyprlock").spawn();
        }
        Ok(())
    }

    async fn unlock(&self) -> Result<()> {
        let _ = self.display.wake_display().await;
        crate::process::signal_processes_by_name("hyprlock", libc::SIGUSR1);
        logind_unlock_session().await;
        Ok(())
    }

    async fn inhibit_idle(&self) -> Result<()> {
        let _ = self.screensaver_inhibit.inhibit("Singularity", "Phone nearby").await;
        self.display.inhibit_idle().await
    }

    async fn uninhibit_idle(&self) -> Result<()> {
        self.screensaver_inhibit.uninhibit().await;
        self.display.uninhibit_idle().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::backend::test_support::FakeDisplayBackend;

    #[tokio::test]
    async fn hyprlock_adapter_uses_injected_display_for_inhibit() {
        let fake = Arc::new(FakeDisplayBackend::new(DisplayServerKind::Wayland));
        let adapter = HyprlockAdapter::new(fake.clone());
        assert_eq!(adapter.name(), "hyprlock");
        assert_eq!(adapter.supported_displays(), &[DisplayServerKind::Wayland]);
        adapter.inhibit_idle().await.unwrap();
        assert!(fake.inhibited.load(std::sync::atomic::Ordering::Relaxed));
    }
}
