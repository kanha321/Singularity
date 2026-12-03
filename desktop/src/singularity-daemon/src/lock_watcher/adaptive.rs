use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use async_trait::async_trait;
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use crate::display::{AdaptiveDisplayBackend, DisplayBackend, DisplayServerKind};
use crate::error::Result;
use super::adapter::ShellAdapter;
use super::detector::resolve_adapter;

type AdapterResolver = Arc<dyn Fn(Arc<dyn DisplayBackend>) -> Pin<Box<dyn Future<Output = Arc<dyn ShellAdapter>> + Send>> + Send + Sync>;
type ListenerPair = (Option<JoinHandle<()>>, Option<JoinHandle<()>>);

/// Self-adapting [`ShellAdapter`] that re-probes when the graphical compositor or shell starts after boot.
pub struct AdaptiveShellAdapter {
    pinned: bool,
    display: Arc<AdaptiveDisplayBackend>,
    resolver: AdapterResolver,
    active: Mutex<Arc<dyn ShellAdapter>>,
    listeners: Mutex<ListenerPair>,
}

impl AdaptiveShellAdapter {
    pub async fn new(configured: Option<&str>, display: Arc<AdaptiveDisplayBackend>) -> Self {
        let owned = configured.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let pinned = owned.is_some();
        let resolver: AdapterResolver = Arc::new(move |disp| {
            let cfg = owned.clone();
            Box::pin(async move { resolve_adapter(cfg.as_deref(), disp).await })
        });
        Self::with_resolver(pinned, display, resolver).await
    }

    pub async fn with_resolver(
        pinned: bool,
        display: Arc<AdaptiveDisplayBackend>,
        resolver: AdapterResolver,
    ) -> Self {
        let disp_dyn: Arc<dyn DisplayBackend> = Arc::clone(&display) as _;
        let initial = resolver(disp_dyn).await;
        Self {
            pinned,
            display,
            resolver,
            active: Mutex::new(initial),
            listeners: Mutex::new((None, None)),
        }
    }

    fn current(&self) -> Arc<dyn ShellAdapter> {
        Arc::clone(&self.active.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Starts initial compositor/shell lock event listeners for `notify`.
    pub fn start_listeners(&self, notify: &Arc<Notify>) {
        let shell = self.current();
        let disp_handle = self.display.start_lock_event_listener(Arc::clone(notify));
        let shell_handle = shell.start_event_listener(Arc::clone(notify));
        let prev = {
            let mut guard = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::replace(&mut *guard, (disp_handle, shell_handle))
        };
        if let Some(h) = prev.0 { h.abort(); }
        if let Some(h) = prev.1 { h.abort(); }
    }

    /// Re-evaluates display backend and shell adapter once if auto-detection has not settled on a shell IPC.
    pub async fn maybe_refresh(&self, notify: &Arc<Notify>) -> bool {
        let display_changed = self.display.refresh_if_auto().is_some();
        let cur = self.current();
        let missing_display_listener = self.listeners.lock().unwrap_or_else(|e| e.into_inner()).0.is_none()
            && self.display.kind() == DisplayServerKind::Wayland;
        if !display_changed && (self.pinned || cur.priority() >= 80) && !missing_display_listener {
            return false;
        }

        let disp_dyn: Arc<dyn DisplayBackend> = Arc::clone(&self.display) as _;
        let next = (self.resolver)(disp_dyn).await;
        let shell_changed = next.name() != cur.name();
        if display_changed || shell_changed {
            let _ = cur.uninhibit_idle().await;
            *self.active.lock().unwrap_or_else(|e| e.into_inner()) = next;
        }
        if display_changed || shell_changed || missing_display_listener {
            self.start_listeners(notify);
            if display_changed || shell_changed {
                notify.notify_waiters();
            }
            return display_changed || shell_changed;
        }
        false
    }
}

#[async_trait]
impl ShellAdapter for AdaptiveShellAdapter {
    fn name(&self) -> &'static str { self.current().name() }
    fn supported_displays(&self) -> &'static [DisplayServerKind] { self.current().supported_displays() }
    fn priority(&self) -> u8 { self.current().priority() }
    async fn is_available(&self) -> bool { self.current().is_available().await }
    async fn is_locked(&self) -> bool { self.current().is_locked().await }
    async fn lock(&self) -> Result<()> { self.current().lock().await }
    async fn unlock(&self) -> Result<()> { self.current().unlock().await }
    async fn inhibit_idle(&self) -> Result<()> { self.current().inhibit_idle().await }
    async fn uninhibit_idle(&self) -> Result<()> { self.current().uninhibit_idle().await }
    fn start_event_listener(&self, notify: Arc<Notify>) -> Option<JoinHandle<()>> {
        self.current().start_event_listener(notify)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::backend::test_support::FakeDisplayBackend;
    use super::super::adapter::test_support::FakeShellAdapter;

    #[tokio::test]
    async fn maybe_refresh_upgrades_fallback_to_higher_priority_shell_on_display_switch() {
        let mode = Arc::new(Mutex::new(DisplayServerKind::X11));
        let mode_ref = Arc::clone(&mode);
        let display = Arc::new(AdaptiveDisplayBackend::with_backends(
            false,
            Arc::new(move || *mode_ref.lock().unwrap()),
            Arc::new(FakeDisplayBackend::new(DisplayServerKind::Wayland)),
            Arc::new(FakeDisplayBackend::new(DisplayServerKind::X11)),
        ));
        let resolver: AdapterResolver = Arc::new(|disp| {
            Box::pin(async move {
                let name = if disp.kind() == DisplayServerKind::Wayland { "dms" } else { "x11_locker" };
                let prio = if disp.kind() == DisplayServerKind::Wayland { 100 } else { 70 };
                Arc::new(FakeShellAdapter::new(name, &[DisplayServerKind::Wayland, DisplayServerKind::X11], prio, true)) as Arc<dyn ShellAdapter>
            })
        });

        let adaptive = AdaptiveShellAdapter::with_resolver(false, display, resolver).await;
        assert_eq!(adaptive.name(), "x11_locker");

        *mode.lock().unwrap() = DisplayServerKind::Wayland;
        let notify = Arc::new(Notify::new());
        assert!(adaptive.maybe_refresh(&notify).await);
        assert_eq!(adaptive.name(), "dms");
        assert!(!adaptive.maybe_refresh(&notify).await);
    }
}
