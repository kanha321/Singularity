use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use wl_clipboard_rs::paste::Seat;
use wl_clipboard_rs::watch::{CancelHandle, ClipboardEvent, ClipboardType, Watcher};
use crate::display::backend::{ClipboardCallback, ClipboardWatcherHandle};

/// Handle allowing caller to cleanly terminate the background Wayland watcher thread.
pub struct WaylandWatcherHandle {
    running: Arc<AtomicBool>,
    cancel: Arc<Mutex<Option<CancelHandle>>>,
}

impl ClipboardWatcherHandle for WaylandWatcherHandle {
    fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(ch) = self.cancel.lock().unwrap_or_else(|e| e.into_inner()).take() {
            ch.cancel();
        }
    }
}

/// Spawns a dedicated thread watching for native Wayland selection changes.
pub fn start_wayland_watcher(on_clip: ClipboardCallback) -> crate::error::Result<WaylandWatcherHandle> {
    let running = Arc::new(AtomicBool::new(true));
    let cancel = Arc::new(Mutex::new(None));
    let running_thread = Arc::clone(&running);
    let cancel_thread = Arc::clone(&cancel);

    thread::Builder::new()
        .name("wayland-clipboard-watcher".into())
        .spawn(move || {
            tracing::info!(target: "wayland_watcher", "Wayland clipboard watcher thread started");
            while running_thread.load(Ordering::SeqCst) {
                super::env::ensure_wayland_env();
                let mut watcher = match Watcher::new(ClipboardType::Regular, Seat::Unspecified) {
                    Ok(w) => {
                        tracing::info!(target: "wayland_watcher", "Connected to Wayland clipboard watcher");
                        w
                    }
                    Err(e) => {
                        tracing::debug!(target: "wayland_watcher", error = %e, "Wayland compositor not ready; retrying in 2s");
                        thread::sleep(Duration::from_secs(2));
                        continue;
                    }
                };
                *cancel_thread.lock().unwrap_or_else(|e| e.into_inner()) = Some(watcher.cancel_handle());
                if !running_thread.load(Ordering::SeqCst) {
                    break;
                }

                while running_thread.load(Ordering::SeqCst) {
                    match watcher.next_event() {
                        Ok(Some(ClipboardEvent::Changed { mime_types, mut offer, .. })) => {
                            if let Some(text) = super::reader::extract_text_from_offer(&mut offer, &mime_types) {
                                if !text.is_empty() {
                                    tracing::debug!(target: "wayland_watcher", len = text.len(), "Forwarding clipboard payload");
                                    on_clip(&text);
                                }
                            }
                        }
                        Ok(Some(ClipboardEvent::Cleared { .. })) => {
                            tracing::trace!(target: "wayland_watcher", "Clipboard cleared event ignored");
                        }
                        Ok(None) => {
                            tracing::info!(target: "wayland_watcher", "Watcher cancelled gracefully");
                            return;
                        }
                        Err(e) => {
                            tracing::warn!(target: "wayland_watcher", error = %e, "Wayland clipboard event stream disconnected; reconnecting");
                            thread::sleep(Duration::from_millis(1000));
                            break;
                        }
                    }
                }
                *cancel_thread.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
            tracing::info!(target: "wayland_watcher", "Wayland clipboard watcher thread terminated");
        })?;

    Ok(WaylandWatcherHandle { running, cancel })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watcher_handle_stop_sets_running_false() {
        let handle = WaylandWatcherHandle {
            running: Arc::new(AtomicBool::new(true)),
            cancel: Arc::new(Mutex::new(None)),
        };
        assert!(handle.running.load(Ordering::SeqCst));
        handle.stop();
        assert!(!handle.running.load(Ordering::SeqCst));
    }
}
