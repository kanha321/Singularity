use std::sync::{Arc, Mutex};
use async_trait::async_trait;
use tokio::sync::Notify;
use crate::error::Result;
use super::backend::{
    ClipboardCallback, ClipboardWatcherHandle, DisplayBackend, DisplayServerKind,
    InputCaptureHandle, InputEventCallback,
};
use super::detect::current_display_kind;
use super::wayland::WaylandBackend;
use super::x11::X11Backend;

type KindDetector = Arc<dyn Fn() -> DisplayServerKind + Send + Sync>;

struct Inner {
    kind: DisplayServerKind,
    active: Arc<dyn DisplayBackend>,
    watcher: Option<Box<dyn ClipboardWatcherHandle>>,
    callback: Option<ClipboardCallback>,
}

struct AdaptiveWatcherHandle {
    slot: Arc<Mutex<Inner>>,
}

impl ClipboardWatcherHandle for AdaptiveWatcherHandle {
    fn stop(&self) {
        let old = self.slot.lock().unwrap_or_else(|e| e.into_inner()).watcher.take();
        if let Some(h) = old {
            h.stop();
        }
    }
}

/// Self-adapting [`DisplayBackend`] that upgrades from pre-login fallback to the live desktop compositor.
pub struct AdaptiveDisplayBackend {
    pinned: bool,
    detector: KindDetector,
    wayland: Arc<dyn DisplayBackend>,
    x11: Arc<dyn DisplayBackend>,
    inner: Arc<Mutex<Inner>>,
}

impl AdaptiveDisplayBackend {
    pub fn new(configured: Option<&str>) -> Self {
        let owned = configured.map(str::to_string);
        let wayland: Arc<dyn DisplayBackend> = Arc::new(WaylandBackend::new());
        let x11: Arc<dyn DisplayBackend> = Arc::new(X11Backend::new());
        Self::with_backends(is_pinned_override(configured), Arc::new(move || current_display_kind(owned.as_deref())), wayland, x11)
    }

    pub fn with_backends(pinned: bool, detector: KindDetector, wayland: Arc<dyn DisplayBackend>, x11: Arc<dyn DisplayBackend>) -> Self {
        let kind = detector();
        let active = match kind { DisplayServerKind::Wayland => Arc::clone(&wayland), DisplayServerKind::X11 => Arc::clone(&x11) };
        tracing::info!(target: "display_detect", display = %kind, "Selected active display backend");
        Self { pinned, detector, wayland, x11, inner: Arc::new(Mutex::new(Inner { kind, active, watcher: None, callback: None })) }
    }

    fn current_backend(&self) -> Arc<dyn DisplayBackend> {
        Arc::clone(&self.inner.lock().unwrap_or_else(|e| e.into_inner()).active)
    }

    /// Re-evaluates display server selection when auto-detected and hot-swaps the clipboard watcher on change.
    pub fn refresh_if_auto(&self) -> Option<DisplayServerKind> {
        if self.pinned {
            return None;
        }
        let next_kind = (self.detector)();
        let next_backend = match next_kind {
            DisplayServerKind::Wayland => Arc::clone(&self.wayland),
            DisplayServerKind::X11 => Arc::clone(&self.x11),
        };

        let (old_watcher, cb) = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if guard.kind == next_kind {
                return None;
            }
            tracing::info!(target: "display_detect", from = %guard.kind, to = %next_kind, "Switching active display backend");
            guard.kind = next_kind;
            guard.active = Arc::clone(&next_backend);
            (guard.watcher.take(), guard.callback.clone())
        };

        if let Some(prev) = old_watcher {
            prev.stop();
        }
        next_backend.ensure_env();
        if let Some(on_clip) = cb {
            match next_backend.start_clipboard_watcher(on_clip) {
                Ok(new_watcher) => {
                    self.inner.lock().unwrap_or_else(|e| e.into_inner()).watcher = Some(new_watcher);
                }
                Err(e) => {
                    tracing::warn!(target: "display_detect", display = %next_kind, error = %e, "Failed starting switched clipboard watcher");
                }
            }
        }
        Some(next_kind)
    }
}

fn is_pinned_override(configured: Option<&str>) -> bool {
    configured
        .map(str::trim)
        .is_some_and(|s| s.eq_ignore_ascii_case("x11") || s.eq_ignore_ascii_case("wayland"))
}

#[async_trait]
impl DisplayBackend for AdaptiveDisplayBackend {
    fn kind(&self) -> DisplayServerKind { self.inner.lock().unwrap_or_else(|e| e.into_inner()).kind }
    fn ensure_env(&self) { self.current_backend().ensure_env(); }

    fn start_clipboard_watcher(&self, on_clip: ClipboardCallback) -> Result<Box<dyn ClipboardWatcherHandle>> {
        let active = self.current_backend();
        let watcher = active.start_clipboard_watcher(Arc::clone(&on_clip))?;
        {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.callback = Some(on_clip);
            guard.watcher = Some(watcher);
        }
        Ok(Box::new(AdaptiveWatcherHandle { slot: Arc::clone(&self.inner) }))
    }

    fn write_clipboard(&self, text: &str) -> Result<()> { self.current_backend().write_clipboard(text) }
    async fn wake_display(&self) -> Result<()> { self.current_backend().wake_display().await }
    async fn inhibit_idle(&self) -> Result<()> { self.current_backend().inhibit_idle().await }
    async fn uninhibit_idle(&self) -> Result<()> { self.current_backend().uninhibit_idle().await }
    fn start_lock_event_listener(&self, notify: Arc<Notify>) -> Option<tokio::task::JoinHandle<()>> {
        self.current_backend().start_lock_event_listener(notify)
    }
    fn start_input_capture(&self, on_event: InputEventCallback) -> Result<Box<dyn InputCaptureHandle>> {
        self.current_backend().start_input_capture(on_event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingBackend {
        kind: DisplayServerKind,
        starts: Arc<AtomicUsize>,
        stops: Arc<AtomicUsize>,
        writes: Mutex<Vec<String>>,
    }

    struct CountingWatcher(Arc<AtomicUsize>);
    impl ClipboardWatcherHandle for CountingWatcher {
        fn stop(&self) { self.0.fetch_add(1, Ordering::SeqCst); }
    }

    impl CountingBackend {
        fn new(kind: DisplayServerKind) -> Arc<Self> {
            Arc::new(Self {
                kind,
                starts: Arc::new(AtomicUsize::new(0)),
                stops: Arc::new(AtomicUsize::new(0)),
                writes: Mutex::new(Vec::new()),
            })
        }
    }

    #[async_trait]
    impl DisplayBackend for CountingBackend {
        fn kind(&self) -> DisplayServerKind { self.kind }
        fn ensure_env(&self) {}
        fn start_clipboard_watcher(&self, _on_clip: ClipboardCallback) -> Result<Box<dyn ClipboardWatcherHandle>> {
            self.starts.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(CountingWatcher(Arc::clone(&self.stops))))
        }
        fn write_clipboard(&self, text: &str) -> Result<()> {
            self.writes.lock().unwrap().push(text.to_string());
            Ok(())
        }
        async fn wake_display(&self) -> Result<()> { Ok(()) }
    }

    #[test]
    fn refresh_if_auto_swaps_clipboard_watcher_and_stops_previous() {
        let mode = Arc::new(Mutex::new(DisplayServerKind::X11));
        let mode_ref = Arc::clone(&mode);
        let wl = CountingBackend::new(DisplayServerKind::Wayland);
        let x11 = CountingBackend::new(DisplayServerKind::X11);
        let adaptive = AdaptiveDisplayBackend::with_backends(
            false,
            Arc::new(move || *mode_ref.lock().unwrap()),
            wl.clone(),
            x11.clone(),
        );

        let handle = adaptive.start_clipboard_watcher(Arc::new(|_| {})).unwrap();
        assert_eq!(adaptive.kind(), DisplayServerKind::X11);
        assert_eq!(x11.starts.load(Ordering::SeqCst), 1);

        *mode.lock().unwrap() = DisplayServerKind::Wayland;
        assert_eq!(adaptive.refresh_if_auto(), Some(DisplayServerKind::Wayland));
        assert_eq!(x11.stops.load(Ordering::SeqCst), 1);
        assert_eq!(wl.starts.load(Ordering::SeqCst), 1);

        adaptive.write_clipboard("via-wayland").unwrap();
        assert_eq!(wl.writes.lock().unwrap().as_slice(), &["via-wayland"]);

        handle.stop();
        assert_eq!(wl.stops.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn refresh_if_auto_respects_pinned_override() {
        let mode = Arc::new(Mutex::new(DisplayServerKind::X11));
        let mode_ref = Arc::clone(&mode);
        let adaptive = AdaptiveDisplayBackend::with_backends(
            true,
            Arc::new(move || *mode_ref.lock().unwrap()),
            CountingBackend::new(DisplayServerKind::Wayland),
            CountingBackend::new(DisplayServerKind::X11),
        );
        *mode.lock().unwrap() = DisplayServerKind::Wayland;
        assert_eq!(adaptive.refresh_if_auto(), None);
        assert_eq!(adaptive.kind(), DisplayServerKind::X11);
    }
}
