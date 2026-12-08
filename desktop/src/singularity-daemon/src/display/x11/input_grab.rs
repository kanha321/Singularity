use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{self, ConnectionExt, EventMask, GrabMode, GrabStatus};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use crate::display::backend::{CapturedInputEvent, ChordAction, ExitChordDetector, InputCaptureHandle, InputEventCallback};
use crate::error::{DaemonError, Result};

pub struct X11CaptureHandle {
    stopped: Arc<AtomicBool>,
    wake_wr: Option<OwnedFd>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl InputCaptureHandle for X11CaptureHandle {
    fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        if let Some(fd) = &self.wake_wr {
            unsafe { libc::write(fd.as_raw_fd(), [1u8; 1].as_ptr().cast(), 1); }
        }
    }
}

impl Drop for X11CaptureHandle {
    fn drop(&mut self) {
        self.stop();
        self.wake_wr.take();
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

pub(crate) fn x11_keycode_to_evdev(x11_code: u8) -> Option<u32> {
    (x11_code >= 8).then(|| (x11_code - 8) as u32)
}

pub(crate) fn map_x11_button(detail: u8, pressed: bool) -> Option<CapturedInputEvent> {
    let linux_button = match detail {
        1 => 0x110, 2 => 0x112, 3 => 0x111, 8 => 0x113, 9 => 0x114,
        4 if pressed => return Some(CapturedInputEvent::MouseScroll { hscroll: 0.0, vscroll: 1.0 }),
        5 if pressed => return Some(CapturedInputEvent::MouseScroll { hscroll: 0.0, vscroll: -1.0 }),
        6 if pressed => return Some(CapturedInputEvent::MouseScroll { hscroll: -1.0, vscroll: 0.0 }),
        7 if pressed => return Some(CapturedInputEvent::MouseScroll { hscroll: 1.0, vscroll: 0.0 }),
        _ => return None,
    };
    Some(CapturedInputEvent::MouseButton { linux_button, pressed })
}

fn create_stop_pipe() -> Result<(OwnedFd, OwnedFd)> {
    let mut fds = [0i32; 2];
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 {
        return Err(DaemonError::Clipboard("Failed creating X11 capture pipe".into()));
    }
    Ok(unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) })
}

fn grab_x11_session(conn: &RustConnection, root: u32) -> Result<u32> {
    let pixmap = conn.generate_id().map_err(|e| DaemonError::Clipboard(e.to_string()))?;
    let cursor = conn.generate_id().map_err(|e| DaemonError::Clipboard(e.to_string()))?;
    let _ = conn.create_pixmap(1, pixmap, root, 1, 1);
    let _ = conn.create_cursor(cursor, pixmap, pixmap, 0, 0, 0, 0, 0, 0, 0, 0);
    let _ = conn.free_pixmap(pixmap);
    let mask = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION;
    let ptr_ok = conn.grab_pointer(false, root, mask, GrabMode::ASYNC, GrabMode::ASYNC, root, cursor, x11rb::CURRENT_TIME)
        .ok().and_then(|c| c.reply().ok()).is_some_and(|r| r.status == GrabStatus::SUCCESS);
    let kbd_ok = conn.grab_keyboard(false, root, x11rb::CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC)
        .ok().and_then(|c| c.reply().ok()).is_some_and(|r| r.status == GrabStatus::SUCCESS);
    if ptr_ok && kbd_ok { return Ok(cursor); }
    ungrab_x11_session(conn, cursor);
    Err(DaemonError::Clipboard("Failed grabbing X11 pointer/keyboard".into()))
}

fn ungrab_x11_session(conn: &RustConnection, cursor: u32) {
    let _ = xproto::ungrab_pointer(conn, x11rb::CURRENT_TIME);
    let _ = xproto::ungrab_keyboard(conn, x11rb::CURRENT_TIME);
    let _ = conn.free_cursor(cursor);
    let _ = conn.flush();
}

fn run_x11_grab(on_event: InputEventCallback, wake_rd: OwnedFd, stopped: Arc<AtomicBool>, ready: mpsc::SyncSender<Result<()>>) {
    let Ok((conn, scr)) = RustConnection::connect(None) else {
        let _ = ready.send(Err(DaemonError::Clipboard("X11 connect failed".into())));
        return;
    };
    let screen = &conn.setup().roots[scr];
    let (root, cx, cy) = (screen.root, (screen.width_in_pixels / 2) as i16, (screen.height_in_pixels / 2) as i16);
    let cursor = match grab_x11_session(&conn, root) {
        Ok(c) => c,
        Err(e) => { let _ = ready.send(Err(e)); return; }
    };
    let _ = conn.warp_pointer(x11rb::NONE, root, 0, 0, 0, 0, cx, cy);
    let _ = conn.flush();
    let _ = ready.send(Ok(()));

    let mut chord = ExitChordDetector::default();
    let x11_fd = conn.stream().as_raw_fd();
    while !stopped.load(Ordering::SeqCst) {
        while let Ok(Some(ev)) = conn.poll_for_event() {
            match ev {
                Event::KeyPress(k) | Event::KeyRelease(k) => {
                    let pressed = matches!(ev, Event::KeyPress(_));
                    if let Some(code) = x11_keycode_to_evdev(k.detail) {
                        match chord.on_key(code, pressed) {
                            ChordAction::Exit => { on_event(CapturedInputEvent::ExitRequested); stopped.store(true, Ordering::SeqCst); break; }
                            ChordAction::Swallow => {}
                            ChordAction::Pass => on_event(CapturedInputEvent::Key { evdev_code: code, pressed }),
                        }
                    }
                }
                Event::ButtonPress(b) => if let Some(m) = map_x11_button(b.detail, true) { on_event(m); },
                Event::ButtonRelease(b) => if let Some(m) = map_x11_button(b.detail, false) { on_event(m); },
                Event::MotionNotify(m) => {
                    let (dx, dy) = ((m.root_x - cx) as f64, (m.root_y - cy) as f64);
                    if dx != 0.0 || dy != 0.0 {
                        on_event(CapturedInputEvent::MouseMotion { dx, dy });
                        let _ = conn.warp_pointer(x11rb::NONE, root, 0, 0, 0, 0, cx, cy);
                        let _ = conn.flush();
                    }
                }
                _ => {}
            }
        }
        if stopped.load(Ordering::SeqCst) { break; }
        let mut pfds = [
            libc::pollfd { fd: x11_fd, events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: wake_rd.as_raw_fd(), events: libc::POLLIN, revents: 0 },
        ];
        if unsafe { libc::poll(pfds.as_mut_ptr(), 2, -1) } < 0 || pfds[1].revents != 0 { break; }
    }
    ungrab_x11_session(&conn, cursor);
}

pub fn start_x11_input_capture(on_event: InputEventCallback) -> Result<Box<dyn InputCaptureHandle>> {
    let (wake_rd, wake_wr) = create_stop_pipe()?;
    let stopped = Arc::new(AtomicBool::new(false));
    let stopped_t = Arc::clone(&stopped);
    let (tx, rx) = mpsc::sync_channel::<Result<()>>(1);
    let thread = std::thread::Builder::new().name("singularity-x11-input".into()).spawn(move || {
        run_x11_grab(on_event, wake_rd, stopped_t, tx);
    }).map_err(|e| DaemonError::Clipboard(format!("Failed spawning X11 capture thread: {e}")))?;
    match rx.recv() {
        Ok(Ok(())) => Ok(Box::new(X11CaptureHandle { stopped, wake_wr: Some(wake_wr), thread: Some(thread) })),
        Ok(Err(e)) => { let _ = thread.join(); Err(e) }
        Err(_) => Err(DaemonError::Clipboard("X11 capture thread exited early".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_x11_keycodes_and_buttons_cleanly() {
        assert_eq!(x11_keycode_to_evdev(38), Some(30));
        assert_eq!(x11_keycode_to_evdev(7), None);
        assert_eq!(map_x11_button(1, true), Some(CapturedInputEvent::MouseButton { linux_button: 0x110, pressed: true }));
        assert_eq!(map_x11_button(4, true), Some(CapturedInputEvent::MouseScroll { hscroll: 0.0, vscroll: 1.0 }));
        assert_eq!(map_x11_button(4, false), None);
    }
}
