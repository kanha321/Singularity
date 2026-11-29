use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use x11rb::connection::Connection;
use x11rb::protocol::xfixes::{self, ConnectionExt as XFixesExt, SelectionEventMask};
use x11rb::protocol::xproto::{ConnectionExt, CreateWindowAux, EventMask, WindowClass};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use crate::display::backend::{ClipboardCallback, ClipboardWatcherHandle};
use crate::error::Result;
use super::atoms::X11Atoms;
use super::selection_read::read_selection_text;

/// Handle allowing callers to stop the X11 clipboard watcher thread.
pub struct X11WatcherHandle {
    running: Arc<AtomicBool>,
}

impl ClipboardWatcherHandle for X11WatcherHandle {
    fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

/// Spawns an event-driven XFixes clipboard watcher listening to `CLIPBOARD` owner changes.
pub fn start_x11_watcher(on_clip: ClipboardCallback, owner_win: Arc<AtomicU32>) -> Result<X11WatcherHandle> {
    let running = Arc::new(AtomicBool::new(true));
    let running_flag = Arc::clone(&running);

    thread::Builder::new()
        .name("x11-clipboard-watcher".into())
        .spawn(move || {
            tracing::info!(target: "x11_watcher", "X11 clipboard watcher thread started");
            while running_flag.load(Ordering::SeqCst) {
                super::env::ensure_x11_env();
                if let Err(err) = run_watch_session(&running_flag, &on_clip, &owner_win) {
                    tracing::debug!(target: "x11_watcher", error = %err, "X11 watcher reconnecting in 2s");
                    thread::sleep(Duration::from_secs(2));
                }
            }
            tracing::info!(target: "x11_watcher", "X11 clipboard watcher thread terminated");
        })?;

    Ok(X11WatcherHandle { running })
}

fn run_watch_session(
    running: &AtomicBool,
    on_clip: &ClipboardCallback,
    owner_win: &AtomicU32,
) -> std::result::Result<(), String> {
    let (conn, screen_num) = RustConnection::connect(None).map_err(|e| e.to_string())?;
    let atoms = X11Atoms::intern(&conn).map_err(|e| e.to_string())?;
    let root = conn.setup().roots[screen_num].root;
    let win = conn.generate_id().map_err(|e| e.to_string())?;
    let aux = CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE);

    conn.create_window(0, win, root, 0, 0, 1, 1, 0, WindowClass::INPUT_ONLY, x11rb::COPY_FROM_PARENT, &aux)
        .map_err(|e| e.to_string())?;
    xfixes::query_version(&conn, 5, 0)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?;
    conn.xfixes_select_selection_input(win, atoms.clipboard, SelectionEventMask::SET_SELECTION_OWNER)
        .map_err(|e| e.to_string())?;
    conn.flush().map_err(|e| e.to_string())?;

    tracing::info!(target: "x11_watcher", "Connected to X11 XFixes clipboard watcher");
    while running.load(Ordering::SeqCst) {
        let ev = conn.wait_for_event().map_err(|e| e.to_string())?;
        if let Event::XfixesSelectionNotify(sel) = ev {
            if sel.selection != atoms.clipboard || sel.owner == x11rb::NONE {
                continue;
            }
            if should_ignore_owner(sel.owner, owner_win.load(Ordering::Relaxed)) {
                tracing::trace!(target: "x11_watcher", "Ignored self-owned X11 clipboard change");
                continue;
            }
            if let Some(text) = read_selection_text(&conn, win, &atoms) {
                tracing::debug!(target: "x11_watcher", len = text.len(), "Forwarding X11 clipboard payload");
                on_clip(&text);
            }
        }
    }
    Ok(())
}

/// Pure helper filtering out selection events owned by Singularity's own X11 writer window.
pub fn should_ignore_owner(event_owner: u32, self_owner_window: u32) -> bool {
    self_owner_window != x11rb::NONE && event_owner == self_owner_window
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_ignore_owner_filters_only_matching_non_none_window() {
        assert!(should_ignore_owner(42, 42));
        assert!(!should_ignore_owner(42, 0));
        assert!(!should_ignore_owner(42, 99));
    }

    #[test]
    fn watcher_handle_stop_flips_running_flag() {
        let h = X11WatcherHandle { running: Arc::new(AtomicBool::new(true)) };
        h.stop();
        assert!(!h.running.load(Ordering::SeqCst));
    }
}
