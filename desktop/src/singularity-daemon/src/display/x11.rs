pub mod atoms;
pub mod clipboard_owner;
pub mod clipboard_watch;
pub mod env;
pub mod input_grab;
pub mod screen;
pub mod selection_read;

use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};
use async_trait::async_trait;
use x11rb::rust_connection::RustConnection;
use crate::error::Result;
use super::backend::{ClipboardCallback, ClipboardWatcherHandle, DisplayBackend, DisplayServerKind, InputCaptureHandle, InputEventCallback};
use self::clipboard_owner::X11ClipboardOwner;

/// Pure-Rust X11 display backend built on `x11rb` (`XFixes`, `DPMS`, and `ScreenSaver`).
pub struct X11Backend {
    owner_window_id: Arc<AtomicU32>,
    owner: Mutex<Option<X11ClipboardOwner>>,
    inhibit_conn: tokio::sync::Mutex<Option<RustConnection>>,
}

impl X11Backend {
    pub fn new() -> Self {
        Self {
            owner_window_id: Arc::new(AtomicU32::new(x11rb::NONE)),
            owner: Mutex::new(None),
            inhibit_conn: tokio::sync::Mutex::new(None),
        }
    }
}

impl Default for X11Backend {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl DisplayBackend for X11Backend {
    fn kind(&self) -> DisplayServerKind {
        DisplayServerKind::X11
    }

    fn ensure_env(&self) {
        env::ensure_x11_env();
    }

    fn start_clipboard_watcher(&self, on_clip: ClipboardCallback) -> Result<Box<dyn ClipboardWatcherHandle>> {
        let handle = clipboard_watch::start_x11_watcher(on_clip, Arc::clone(&self.owner_window_id))?;
        Ok(Box::new(handle))
    }

    fn write_clipboard(&self, text: &str) -> Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        env::ensure_x11_env();
        let mut guard = self.owner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = Some(X11ClipboardOwner::start(Arc::clone(&self.owner_window_id))?);
        }
        if let Some(owner) = guard.as_ref() {
            owner.set_text(text)?;
        }
        Ok(())
    }

    async fn wake_display(&self) -> Result<()> {
        let _ = tokio::task::spawn_blocking(screen::wake_x11_display).await;
        Ok(())
    }

    async fn inhibit_idle(&self) -> Result<()> {
        screen::set_x11_idle_inhibit(&self.inhibit_conn, true).await
    }

    async fn uninhibit_idle(&self) -> Result<()> {
        screen::set_x11_idle_inhibit(&self.inhibit_conn, false).await
    }

    fn start_input_capture(&self, on_event: InputEventCallback) -> Result<Box<dyn InputCaptureHandle>> {
        input_grab::start_x11_input_capture(on_event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x11_backend_reports_x11_kind_and_skips_empty_write() {
        let backend = X11Backend::new();
        assert_eq!(backend.kind(), DisplayServerKind::X11);
        assert!(backend.write_clipboard("").is_ok());
    }
}
