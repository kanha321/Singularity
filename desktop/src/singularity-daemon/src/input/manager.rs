use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch, Mutex, Notify};
use singularity_protocol::{
    RemoteInputStatus, HID_ID_KEYBOARD, HID_ID_MOUSE, KEYBOARD_REPORT_DESC, MOUSE_REPORT_DESC,
};
use crate::display::{CapturedInputEvent, DisplayBackend, InputCaptureHandle};
use crate::error::{DaemonError, Result};
use crate::lifecycle::SessionSnapshot;
use crate::scrcpy_control::ScrcpyControlHub;

const TOGGLE_DEBOUNCE: Duration = Duration::from_millis(450);

struct ActiveSession {
    id: u64,
    capture: Option<Box<dyn InputCaptureHandle>>,
    pump_task: tokio::task::JoinHandle<()>,
}

/// Orchestrates Wayland/X11 input grabbing and scrcpy UHID injection lifecycle.
pub struct InputManager {
    hub: Arc<ScrcpyControlHub>,
    display: Arc<dyn DisplayBackend>,
    lifecycle: OnceLock<(watch::Receiver<SessionSnapshot>, Arc<Notify>)>,
    session: Mutex<Option<ActiveSession>>,
    last_toggle: Mutex<Option<Instant>>,
    active_flag: AtomicBool,
    next_id: AtomicU64,
    emit_toast: bool,
}

impl InputManager {
    pub fn new(hub: Arc<ScrcpyControlHub>, display: Arc<dyn DisplayBackend>, emit_toast: bool) -> Arc<Self> {
        Arc::new(Self {
            hub, display, lifecycle: OnceLock::new(), session: Mutex::new(None),
            last_toggle: Mutex::new(None), active_flag: AtomicBool::new(false), next_id: AtomicU64::new(1), emit_toast,
        })
    }

    pub fn bind_lifecycle(&self, rx: watch::Receiver<SessionSnapshot>, wake: Arc<Notify>) { let _ = self.lifecycle.set((rx, wake)); }
    pub fn hub(&self) -> &Arc<ScrcpyControlHub> { &self.hub }
    pub fn is_active(&self) -> bool { self.active_flag.load(Ordering::Relaxed) }

    pub async fn status(&self) -> RemoteInputStatus {
        let connected = self.hub.is_connected().await;
        RemoteInputStatus { active: self.is_active(), connected, hid_ready: connected }
    }

    pub async fn enable_from_hotkey(self: &Arc<Self>) -> Result<RemoteInputStatus> {
        let mut lt = self.last_toggle.lock().await;
        if lt.is_some_and(|t| t.elapsed() < TOGGLE_DEBOUNCE) { return Ok(self.status().await); }
        *lt = Some(Instant::now());
        drop(lt);
        if self.is_active() { Ok(self.status().await) } else { self.set_enabled(true).await }
    }

    pub async fn toggle(self: &Arc<Self>) -> Result<RemoteInputStatus> {
        let mut lt = self.last_toggle.lock().await;
        if lt.is_some_and(|t| t.elapsed() < TOGGLE_DEBOUNCE) {
            return Ok(self.status().await);
        }
        *lt = Some(Instant::now());
        drop(lt);
        let next = !self.is_active();
        self.set_enabled(next).await
    }

    pub async fn set_enabled(self: &Arc<Self>, enabled: bool) -> Result<RemoteInputStatus> {
        let mut guard = self.session.lock().await;
        if enabled == guard.is_some() {
            return Ok(self.status().await);
        }
        if !enabled {
            if let Some(active) = guard.take() {
                self.teardown_session(active, false).await;
            }
            return Ok(self.status().await);
        }

        if !self.hub.is_connected().await {
            return Err(DaemonError::AdbTunnel("No connected Android device (scrcpy control offline)".into()));
        }
        self.hub.send_uhid_create(HID_ID_KEYBOARD, KEYBOARD_REPORT_DESC).await?;
        if let Err(e) = self.hub.send_uhid_create(HID_ID_MOUSE, MOUSE_REPORT_DESC).await {
            let _ = self.hub.send_uhid_destroy(HID_ID_KEYBOARD).await;
            return Err(e);
        }

        let (tx, rx) = mpsc::unbounded_channel::<CapturedInputEvent>();
        let capture = match self.display.start_input_capture(Arc::new(move |ev| { let _ = tx.send(ev); })) {
            Ok(c) => c,
            Err(e) => {
                let _ = tokio::time::timeout(Duration::from_millis(150), super::pump::release_remote_hid(&self.hub)).await;
                return Err(e);
            }
        };

        let session_rx = self.lifecycle.get().map(|(srx, wake)| {
            wake.notify_one();
            srx.clone()
        });
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.active_flag.store(true, Ordering::Relaxed);
        let pump_task = tokio::spawn(super::pump::run_event_pump(Arc::clone(self), id, rx, session_rx));

        *guard = Some(ActiveSession { id, capture: Some(capture), pump_task });
        tracing::info!(target: "input_manager", "Remote input forwarding enabled");
        if self.emit_toast { super::pump::spawn_status_toast(true, false); }
        Ok(self.status().await)
    }

    pub(super) async fn disable_if_matching(&self, id: u64, dropped: bool) {
        let mut guard = self.session.lock().await;
        if guard.as_ref().is_some_and(|s| s.id == id) {
            if let Some(active) = guard.take() {
                self.teardown_session(active, dropped).await;
            }
        }
    }

    async fn teardown_session(&self, mut active: ActiveSession, dropped: bool) {
        self.active_flag.store(false, Ordering::Relaxed);
        *self.last_toggle.lock().await = Some(Instant::now());
        if let Some(c) = active.capture.take() {
            c.stop();
            drop(c);
        }
        active.pump_task.abort();
        let link_alive = self.hub.is_connected().await;
        if link_alive {
            let _ = tokio::time::timeout(Duration::from_millis(150), super::pump::release_remote_hid(&self.hub)).await;
        }
        if self.emit_toast { super::pump::spawn_status_toast(false, dropped || !link_alive); }
        tracing::info!(target: "input_manager", dropped, link_alive, "Remote input forwarding disabled");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;
    use singularity_protocol::{PauseReason, SessionPhase};
    use crate::display::backend::test_support::FakeDisplayBackend;
    use crate::display::DisplayServerKind;

    #[tokio::test]
    async fn manager_sends_uhid_create_and_destroy_on_enable_disable() {
        let hub = ScrcpyControlHub::new();
        let (client, mut server) = tokio::io::duplex(2048);
        let _w = hub.attach_writer(client).await;
        let display = Arc::new(FakeDisplayBackend::new(DisplayServerKind::Wayland));
        let mgr = InputManager::new(Arc::clone(&hub), display.clone(), false);

        let st = mgr.set_enabled(true).await.unwrap();
        assert!(st.active);
        assert_eq!(display.capture_starts.load(Ordering::Relaxed), 1);

        let mut hdr = [0u8; 10];
        server.read_exact(&mut hdr).await.unwrap();
        assert_eq!(hdr[0], singularity_protocol::TYPE_UHID_CREATE);
        assert_eq!(u16::from_be_bytes([hdr[1], hdr[2]]), HID_ID_KEYBOARD);

        let st = mgr.set_enabled(false).await.unwrap();
        assert!(!st.active);
        assert_eq!(display.capture_stops.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn connection_detach_automatically_releases_active_input() {
        let hub = ScrcpyControlHub::new();
        let (client, mut _server) = tokio::io::duplex(4096);
        let _w = hub.attach_writer(client).await;
        let display = Arc::new(FakeDisplayBackend::new(DisplayServerKind::Wayland));
        let mgr = InputManager::new(Arc::clone(&hub), display.clone(), false);

        assert!(mgr.set_enabled(true).await.unwrap().active);
        hub.detach().await;

        tokio::time::timeout(Duration::from_secs(1), async {
            while mgr.is_active() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }).await.expect("InputManager did not auto-release on hub detach");

        assert!(!mgr.is_active());
        assert_eq!(display.capture_stops.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn lifecycle_pause_or_disconnect_releases_active_input() {
        let hub = ScrcpyControlHub::new();
        let (client, mut _server) = tokio::io::duplex(4096);
        let _w = hub.attach_writer(client).await;
        let display = Arc::new(FakeDisplayBackend::new(DisplayServerKind::Wayland));
        let mgr = InputManager::new(Arc::clone(&hub), display.clone(), false);
        let (tx, rx) = watch::channel(SessionSnapshot {
            serial: Some("dev".into()), phase: SessionPhase::Connected, generation: 1,
        });
        mgr.bind_lifecycle(rx, Arc::new(Notify::new()));

        assert!(mgr.set_enabled(true).await.unwrap().active);
        tx.send(SessionSnapshot {
            serial: Some("dev".into()), phase: SessionPhase::Paused(PauseReason::TransientLinkLoss), generation: 1,
        }).unwrap();

        tokio::time::timeout(Duration::from_secs(1), async {
            while mgr.is_active() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }).await.expect("InputManager did not auto-release on lifecycle pause");
        assert_eq!(display.capture_stops.load(Ordering::Relaxed), 1);
    }
}
