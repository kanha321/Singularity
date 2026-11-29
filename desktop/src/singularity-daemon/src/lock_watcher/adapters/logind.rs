use std::sync::Arc;
use async_trait::async_trait;
use tokio::sync::Notify;
use crate::display::{DisplayBackend, DisplayServerKind};
use crate::error::Result;
use super::super::adapter::ShellAdapter;
use super::helpers::{
    any_process_running, logind_is_locked_hint, logind_lock_session, logind_unlock_session,
};
use super::screensaver::{
    screensaver_get_active, screensaver_lock, screensaver_set_active,
    spawn_screensaver_signal_listener, ScreenSaverInhibitor,
};

const DISPLAYS: &[DisplayServerKind] = &[DisplayServerKind::Wayland, DisplayServerKind::X11];
const GENERIC_LOCKERS: &[&str] = &[
    "swaylock", "swaylock-effects", "swaylock-plugin", "waylock", "gtklock",
    "physlock", "slock", "i3lock", "kscreenlocker",
];

/// Universal display-agnostic fallback adapter built on `systemd-logind`,
/// `org.freedesktop.ScreenSaver`, and the active [`DisplayBackend`].
pub struct LogindAdapter {
    display: Arc<dyn DisplayBackend>,
    screensaver_inhibit: ScreenSaverInhibitor,
}

impl LogindAdapter {
    pub fn new(display: Arc<dyn DisplayBackend>) -> Self {
        Self { display, screensaver_inhibit: ScreenSaverInhibitor::new() }
    }
}

#[async_trait]
impl ShellAdapter for LogindAdapter {
    fn name(&self) -> &'static str {
        "logind"
    }

    fn supported_displays(&self) -> &'static [DisplayServerKind] {
        DISPLAYS
    }

    fn priority(&self) -> u8 {
        10
    }

    async fn is_available(&self) -> bool {
        true
    }

    async fn is_locked(&self) -> bool {
        if any_process_running(GENERIC_LOCKERS).await {
            return true;
        }
        if logind_is_locked_hint().await {
            return true;
        }
        screensaver_get_active().await
    }

    async fn lock(&self) -> Result<()> {
        let _ = screensaver_lock().await;
        logind_lock_session().await;
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
        Ok(())
    }

    async fn unlock(&self) -> Result<()> {
        let _ = screensaver_set_active(false).await;
        logind_unlock_session().await;
        let _ = self.display.wake_display().await;
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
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
    async fn logind_adapter_supports_both_displays_and_delegates_inhibit() {
        let fake = Arc::new(FakeDisplayBackend::new(DisplayServerKind::X11));
        let adapter = LogindAdapter::new(fake.clone());
        assert_eq!(adapter.name(), "logind");
        assert_eq!(adapter.supported_displays(), &[DisplayServerKind::Wayland, DisplayServerKind::X11]);
        adapter.inhibit_idle().await.unwrap();
        assert!(fake.inhibited.load(std::sync::atomic::Ordering::Relaxed));
    }
}
