use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::runtime::Handle;
use super::manager::InputManager;

const EV_KEY: u16 = 1;
const KEY_ESC: u16 = 1;
const KEY_LEFTALT: u16 = 56;
const KEY_RIGHTALT: u16 = 100;
const KEY_LEFTMETA: u16 = 125;
const KEY_RIGHTMETA: u16 = 126;

#[repr(C)]
struct RawInputEvent {
    time: libc::timeval,
    type_: u16,
    code: u16,
    value: i32,
}

#[derive(Default)]
pub(crate) struct HotkeyChordTracker {
    super_mask: u8,
    alt_mask: u8,
    armed: bool,
}

impl HotkeyChordTracker {
    /// Fires on `Super + Alt + Esc` key release so the overlay starts only after `Esc` is released cleanly.
    pub(crate) fn on_key(&mut self, code: u16, value: i32, active: bool) -> bool {
        if value == 2 { return false; }
        let pressed = value == 1;
        match code {
            KEY_LEFTMETA => if pressed { self.super_mask |= 1 } else { self.super_mask &= !1 },
            KEY_RIGHTMETA => if pressed { self.super_mask |= 2 } else { self.super_mask &= !2 },
            KEY_LEFTALT => if pressed { self.alt_mask |= 1 } else { self.alt_mask &= !1 },
            KEY_RIGHTALT => if pressed { self.alt_mask |= 2 } else { self.alt_mask &= !2 },
            KEY_ESC if pressed => {
                self.armed = !active && self.super_mask != 0 && self.alt_mask != 0;
            }
            KEY_ESC if !pressed && self.armed => {
                self.armed = false;
                return !active;
            }
            _ => if !pressed && (self.super_mask == 0 || self.alt_mask == 0) { self.armed = false; }
        }
        false
    }
}

/// Starts a passive non-grabbing `Super + Alt + Esc` trigger listener for idle-to-phone switching.
pub fn start_idle_hotkey_listener(manager: Arc<InputManager>, rt: Handle) {
    let _ = std::thread::Builder::new()
        .name("singularity-hotkey".into())
        .spawn(move || poll_hotkeys(manager, rt));
}

fn open_input_fds() -> Vec<libc::c_int> {
    let Ok(entries) = fs::read_dir("/dev/input") else { return Vec::new(); };
    let mut fds = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with("event") { continue; }
        let mut bytes = entry.path().as_os_str().as_bytes().to_vec();
        bytes.push(0);
        let fd = unsafe { libc::open(bytes.as_ptr().cast(), libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC) };
        if fd >= 0 { fds.push(fd); }
    }
    fds
}

fn close_fds(fds: &[libc::c_int]) {
    for &fd in fds { unsafe { libc::close(fd); } }
}

fn poll_hotkeys(manager: Arc<InputManager>, rt: Handle) {
    let mut fds = open_input_fds();
    let mut last_scan = Instant::now();
    let mut tracker = HotkeyChordTracker::default();
    let ev_size = std::mem::size_of::<RawInputEvent>();
    let mut buf = [0u8; std::mem::size_of::<RawInputEvent>()];

    loop {
        if fds.is_empty() || last_scan.elapsed() >= Duration::from_secs(30) {
            close_fds(&fds);
            fds = open_input_fds();
            last_scan = Instant::now();
            if fds.is_empty() { std::thread::sleep(Duration::from_secs(5)); continue; }
        }
        let mut pfds: Vec<_> = fds.iter().map(|&fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 }).collect();
        if unsafe { libc::poll(pfds.as_mut_ptr(), pfds.len() as libc::nfds_t, 1000) } > 0 {
            for pfd in &pfds {
                if (pfd.revents & libc::POLLIN) == 0 { continue; }
                loop {
                    let n = unsafe { libc::read(pfd.fd, buf.as_mut_ptr().cast(), ev_size) };
                    if n != ev_size as isize { break; }
                    let ev = unsafe { std::ptr::read_unaligned(buf.as_ptr().cast::<RawInputEvent>()) };
                    if ev.type_ == EV_KEY && tracker.on_key(ev.code, ev.value, manager.is_active()) {
                        let mgr = Arc::clone(&manager);
                        rt.spawn(async move {
                            if let Err(e) = mgr.enable_from_hotkey().await {
                                tracing::debug!(target: "input_hotkey", error = %e, "Hotkey toggle skipped");
                            }
                        });
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_chord_tracker_fires_once_on_esc_release_only_when_idle() {
        let mut t = HotkeyChordTracker::default();
        assert!(!t.on_key(KEY_LEFTMETA, 1, false));
        assert!(!t.on_key(KEY_LEFTALT, 1, false));
        assert!(!t.on_key(KEY_ESC, 1, false));
        assert!(t.on_key(KEY_ESC, 0, false));
        assert!(!t.on_key(KEY_ESC, 0, false));

        // Pressing Esc while already active must never arm re-entry on release.
        assert!(!t.on_key(KEY_ESC, 1, true));
        assert!(!t.on_key(KEY_ESC, 0, false));
    }
}
