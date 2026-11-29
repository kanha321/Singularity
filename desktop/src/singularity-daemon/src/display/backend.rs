use std::fmt;
use std::sync::Arc;
use async_trait::async_trait;
use tokio::sync::Notify;
use crate::error::Result;

/// Active Linux display server protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DisplayServerKind {
    Wayland,
    X11,
}

impl DisplayServerKind {
    /// Returns lowercase canonical identifier for logs and CLI overrides.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Wayland => "wayland",
            Self::X11 => "x11",
        }
    }
}

impl fmt::Display for DisplayServerKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Callback invoked whenever the local desktop clipboard changes.
pub type ClipboardCallback = Arc<dyn Fn(&str) + Send + Sync>;

/// Handle allowing callers to cleanly stop a running clipboard watcher thread.
pub trait ClipboardWatcherHandle: Send + Sync {
    #[allow(dead_code)]
    fn stop(&self);
}

/// Display-server abstraction isolating Wayland and X11 specifics from desktop features.
#[async_trait]
pub trait DisplayBackend: Send + Sync {
    /// Display protocol handled by this backend instance.
    fn kind(&self) -> DisplayServerKind;

    /// Ensures session display variables (`WAYLAND_DISPLAY` / `DISPLAY`) are resolved when missing.
    fn ensure_env(&self);

    /// Spawns a background watcher forwarding local clipboard changes into `on_clip`.
    fn start_clipboard_watcher(&self, on_clip: ClipboardCallback) -> Result<Box<dyn ClipboardWatcherHandle>>;

    /// Writes UTF-8 text into the local desktop clipboard.
    fn write_clipboard(&self, text: &str) -> Result<()>;

    /// Wakes sleeping displays or issues a display-level wake cue before/during unlock.
    async fn wake_display(&self) -> Result<()>;

    /// Enables display-protocol idle inhibition when no desktop shell inhibitor handles it.
    async fn inhibit_idle(&self) -> Result<()> {
        Ok(())
    }

    /// Releases display-protocol idle inhibition.
    async fn uninhibit_idle(&self) -> Result<()> {
        Ok(())
    }

    /// Starts an optional display/compositor event listener signaling instant lock state transitions.
    fn start_lock_event_listener(&self, _notify: Arc<Notify>) -> Option<tokio::task::JoinHandle<()>> {
        None
    }
}

#[cfg(test)]
pub mod test_support {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Mutex;

    /// Deterministic offline test double implementing [`DisplayBackend`] with zero I/O.
    pub struct FakeDisplayBackend {
        pub kind: DisplayServerKind,
        pub writes: Mutex<Vec<String>>,
        pub wake_calls: AtomicUsize,
        pub inhibited: AtomicBool,
    }

    impl FakeDisplayBackend {
        pub fn new(kind: DisplayServerKind) -> Self {
            Self {
                kind,
                writes: Mutex::new(Vec::new()),
                wake_calls: AtomicUsize::new(0),
                inhibited: AtomicBool::new(false),
            }
        }
    }

    struct NoopWatcher;
    impl ClipboardWatcherHandle for NoopWatcher {
        fn stop(&self) {}
    }

    #[async_trait]
    impl DisplayBackend for FakeDisplayBackend {
        fn kind(&self) -> DisplayServerKind { self.kind }
        fn ensure_env(&self) {}
        fn start_clipboard_watcher(&self, _on_clip: ClipboardCallback) -> Result<Box<dyn ClipboardWatcherHandle>> {
            Ok(Box::new(NoopWatcher))
        }
        fn write_clipboard(&self, text: &str) -> Result<()> {
            self.writes.lock().unwrap().push(text.to_string());
            Ok(())
        }
        async fn wake_display(&self) -> Result<()> {
            self.wake_calls.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
        async fn inhibit_idle(&self) -> Result<()> {
            self.inhibited.store(true, Ordering::Relaxed);
            Ok(())
        }
        async fn uninhibit_idle(&self) -> Result<()> {
            self.inhibited.store(false, Ordering::Relaxed);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fake_display_backend_records_writes_wake_and_inhibit() {
        let backend = test_support::FakeDisplayBackend::new(DisplayServerKind::X11);
        assert_eq!(backend.kind().as_str(), "x11");
        backend.write_clipboard("hello").unwrap();
        backend.wake_display().await.unwrap();
        backend.inhibit_idle().await.unwrap();
        assert_eq!(backend.writes.lock().unwrap().as_slice(), &["hello"]);
        assert_eq!(backend.wake_calls.load(std::sync::atomic::Ordering::Relaxed), 1);
        assert!(backend.inhibited.load(std::sync::atomic::Ordering::Relaxed));
        backend.uninhibit_idle().await.unwrap();
        assert!(!backend.inhibited.load(std::sync::atomic::Ordering::Relaxed));
    }
}
