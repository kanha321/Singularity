use std::sync::Arc;
use async_trait::async_trait;
use tokio::process::Command;
use tokio::sync::Notify;
use crate::display::{DisplayBackend, DisplayServerKind};
use crate::error::Result;
use super::super::adapter::ShellAdapter;
use super::helpers::{
    any_process_running, binary_exists, logind_is_locked_hint, logind_lock_session, logind_unlock_session,
};
use super::screensaver::{
    screensaver_get_active, screensaver_has_owner, screensaver_lock, screensaver_set_active,
    spawn_screensaver_signal_listener, ScreenSaverInhibitor,
};

const DISPLAYS: &[DisplayServerKind] = &[DisplayServerKind::X11];
const X11_LOCKER_PROCS: &[&str] = &[
    "i3lock", "i3lock-color", "slock", "xsecurelock", "xscreensaver",
    "light-locker", "xfce4-screensaver", "mate-screensaver", "cinnamon-screensaver", "kscreenlocker",
];
const STANDALONE_LOCKER_BINS: &[&str] = &["i3lock", "i3lock-color", "slock", "xsecurelock"];

/// Shell & locker adapter for X11 sessions (DE screensavers and standalone X11 lockers).
pub struct X11LockerAdapter {
    display: Arc<dyn DisplayBackend>,
    screensaver_inhibit: ScreenSaverInhibitor,
}

impl X11LockerAdapter {
    pub fn new(display: Arc<dyn DisplayBackend>) -> Self {
        Self { display, screensaver_inhibit: ScreenSaverInhibitor::new() }
    }
}

#[async_trait]
impl ShellAdapter for X11LockerAdapter {
    fn name(&self) -> &'static str {
        "x11_locker"
    }

    fn supported_displays(&self) -> &'static [DisplayServerKind] {
        DISPLAYS
    }

    fn priority(&self) -> u8 {
        70
    }

    async fn is_available(&self) -> bool {
        if screensaver_has_owner().await || any_process_running(X11_LOCKER_PROCS).await {
            return true;
        }
        for bin in STANDALONE_LOCKER_BINS {
            if binary_exists(bin).await {
                return true;
            }
        }
        binary_exists("xdg-screensaver").await
    }

    async fn is_locked(&self) -> bool {
        if any_process_running(X11_LOCKER_PROCS).await {
            return true;
        }
        if screensaver_get_active().await {
            return true;
        }
        logind_is_locked_hint().await
    }

    async fn lock(&self) -> Result<()> {
        if screensaver_lock().await {
            logind_lock_session().await;
            return Ok(());
        }
        if binary_exists("xdg-screensaver").await
            && Command::new("xdg-screensaver").arg("lock").status().await.is_ok_and(|s| s.success())
        {
            logind_lock_session().await;
            return Ok(());
        }
        for bin in STANDALONE_LOCKER_BINS {
            if binary_exists(bin).await {
                let _ = Command::new(bin).spawn();
                break;
            }
        }
        logind_lock_session().await;
        Ok(())
    }

    async fn unlock(&self) -> Result<()> {
        let _ = self.display.wake_display().await;
        let _ = screensaver_set_active(false).await;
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

    fn start_event_listener(&self, notify: Arc<Notify>) -> Option<tokio::task::JoinHandle<()>> {
        spawn_screensaver_signal_listener(notify)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::backend::test_support::FakeDisplayBackend;

    #[tokio::test]
    async fn x11_locker_adapter_delegates_wake_and_inhibit_to_display() {
        let fake = Arc::new(FakeDisplayBackend::new(DisplayServerKind::X11));
        let adapter = X11LockerAdapter::new(fake.clone());
        assert_eq!(adapter.name(), "x11_locker");
        assert_eq!(adapter.supported_displays(), &[DisplayServerKind::X11]);
        adapter.inhibit_idle().await.unwrap();
        assert!(fake.inhibited.load(std::sync::atomic::Ordering::Relaxed));
        adapter.uninhibit_idle().await.unwrap();
        assert!(!fake.inhibited.load(std::sync::atomic::Ordering::Relaxed));
    }
}
