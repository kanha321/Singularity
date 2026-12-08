pub mod env;
pub mod hypr_socket2;
pub mod input_dispatch;
pub mod input_grab;
pub mod input_handlers;
pub mod input_overlay;
pub mod reader;
pub mod screen;
pub mod watcher;
pub mod writer;

use std::sync::Arc;
use async_trait::async_trait;
use tokio::sync::Notify;
use crate::error::{DaemonError, Result};
use super::backend::{ClipboardCallback, ClipboardWatcherHandle, DisplayBackend, DisplayServerKind, InputCaptureHandle, InputEventCallback};

/// Wayland display backend powered by `wl-clipboard-rs`, `wtype`, and optional Hyprland socket2.
#[derive(Debug, Default)]
pub struct WaylandBackend;

impl WaylandBackend {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl DisplayBackend for WaylandBackend {
    fn kind(&self) -> DisplayServerKind {
        DisplayServerKind::Wayland
    }

    fn ensure_env(&self) {
        env::ensure_wayland_env();
    }

    fn start_clipboard_watcher(&self, on_clip: ClipboardCallback) -> Result<Box<dyn ClipboardWatcherHandle>> {
        let handle = watcher::start_wayland_watcher(on_clip)?;
        Ok(Box::new(handle))
    }

    fn write_clipboard(&self, text: &str) -> Result<()> {
        writer::WaylandClipboardWriter::write_text(text)
            .map_err(|e| DaemonError::Clipboard(e.to_string()))
    }

    async fn wake_display(&self) -> Result<()> {
        screen::wake_wayland_display().await;
        Ok(())
    }

    fn start_lock_event_listener(&self, notify: Arc<Notify>) -> Option<tokio::task::JoinHandle<()>> {
        hypr_socket2::start_socket2_listener(notify)
    }

    fn start_input_capture(&self, on_event: InputEventCallback) -> Result<Box<dyn InputCaptureHandle>> {
        input_grab::start_wayland_input_capture(on_event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wayland_backend_reports_wayland_kind_and_accepts_empty_write() {
        let backend = WaylandBackend::new();
        assert_eq!(backend.kind(), DisplayServerKind::Wayland);
        assert!(backend.write_clipboard("").is_ok());
    }
}
