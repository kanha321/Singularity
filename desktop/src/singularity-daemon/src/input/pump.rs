use std::sync::Arc;
use tokio::sync::{mpsc, watch};
use singularity_protocol::{PauseReason, SessionPhase, HID_ID_KEYBOARD, HID_ID_MOUSE};
use crate::display::CapturedInputEvent;
use crate::error::Result;
use crate::lifecycle::SessionSnapshot;
use crate::scrcpy_control::ScrcpyControlHub;
use super::hid_state::HidInputState;
use super::manager::InputManager;

fn trigger_release(mgr: Arc<InputManager>, id: u64, dropped: bool) {
    tokio::spawn(async move { mgr.disable_if_matching(id, dropped).await; });
}

fn phase_release_reason(phase: SessionPhase) -> Option<bool> {
    match phase {
        SessionPhase::Paused(PauseReason::WorkstationLocked) => Some(false),
        SessionPhase::Paused(PauseReason::TransientLinkLoss)
        | SessionPhase::Disconnecting(_)
        | SessionPhase::Disconnected => Some(true),
        SessionPhase::Connecting | SessionPhase::Connected => None,
    }
}

async fn wait_for_session_release(rx: &mut Option<watch::Receiver<SessionSnapshot>>) -> bool {
    let Some(r) = rx else {
        std::future::pending::<()>().await;
        unreachable!();
    };
    loop {
        if r.changed().await.is_err() {
            *rx = None;
            std::future::pending::<()>().await;
            unreachable!();
        }
        let phase = r.borrow_and_update().phase;
        if let Some(dropped) = phase_release_reason(phase) {
            return dropped;
        }
    }
}

async fn dispatch_event(mgr: &InputManager, hid: &mut HidInputState, ev: CapturedInputEvent) -> Result<()> {
    match ev {
        CapturedInputEvent::Key { evdev_code, pressed } => {
            if let Some(rpt) = hid.process_key(evdev_code, pressed) {
                mgr.hub().send_uhid_input(rpt.hid_id, &rpt.data, false).await?;
            }
        }
        CapturedInputEvent::MouseButton { linux_button, pressed } => {
            if let Some(rpt) = hid.process_mouse_button(linux_button, pressed) {
                mgr.hub().send_uhid_input(rpt.hid_id, &rpt.data, false).await?;
            }
        }
        CapturedInputEvent::MouseMotion { dx, dy } => {
            for rpt in hid.process_mouse_motion(dx, dy) {
                mgr.hub().send_uhid_input(rpt.hid_id, &rpt.data, true).await?;
            }
        }
        CapturedInputEvent::MouseScroll { hscroll, vscroll } => {
            if let Some(rpt) = hid.process_mouse_scroll(hscroll, vscroll) {
                mgr.hub().send_uhid_input(rpt.hid_id, &rpt.data, false).await?;
            }
        }
        CapturedInputEvent::ExitRequested => {}
    }
    Ok(())
}

pub(super) async fn run_event_pump(
    mgr: Arc<InputManager>,
    id: u64,
    mut rx: mpsc::UnboundedReceiver<CapturedInputEvent>,
    mut session_rx: Option<watch::Receiver<SessionSnapshot>>,
) {
    let mut hid = HidInputState::new();
    hid.set_device_leds(mgr.hub().led_mask());
    let mut led_rx = mgr.hub().subscribe_leds();
    let mut conn_rx = mgr.hub().subscribe_connection();
    if !*conn_rx.borrow_and_update() {
        trigger_release(mgr, id, true);
        return;
    }
    if let Some(ref mut sr) = session_rx {
        if let Some(dropped) = phase_release_reason(sr.borrow_and_update().phase) {
            trigger_release(mgr, id, dropped);
            return;
        }
    }
    loop {
        tokio::select! {
            ev = rx.recv() => match ev {
                Some(CapturedInputEvent::ExitRequested) | None => {
                    trigger_release(mgr, id, false);
                    break;
                }
                Some(event) => {
                    if let Err(e) = dispatch_event(&mgr, &mut hid, event).await {
                        tracing::warn!(target: "input_manager", error = %e, "UHID write failed; releasing desktop input");
                        trigger_release(mgr, id, true);
                        break;
                    }
                }
            },
            dropped = wait_for_session_release(&mut session_rx) => {
                tracing::warn!(target: "input_manager", dropped, "Session lifecycle triggered remote input release");
                trigger_release(mgr, id, dropped);
                break;
            }
            res = conn_rx.changed() => {
                if res.is_err() || !*conn_rx.borrow_and_update() {
                    tracing::warn!(target: "input_manager", "Scrcpy control link disconnected; releasing desktop input");
                    trigger_release(mgr, id, true);
                    break;
                }
            }
            res = led_rx.changed() => {
                if res.is_ok() { hid.set_device_leds(*led_rx.borrow_and_update()); }
            }
        }
    }
}

pub(super) async fn release_remote_hid(hub: &ScrcpyControlHub) {
    let mut reset = HidInputState::new();
    for rpt in reset.release_all_reports() {
        let _ = hub.send_uhid_input(rpt.hid_id, &rpt.data, false).await;
    }
    let _ = hub.send_uhid_destroy(HID_ID_KEYBOARD).await;
    let _ = hub.send_uhid_destroy(HID_ID_MOUSE).await;
}

pub(super) fn spawn_status_toast(enabled: bool, dropped: bool) {
    let body = match (enabled, dropped) {
        (true, _) => "Mouse & keyboard forwarding ON (Super+Alt+Esc to release)",
        (false, true) => "Connection dropped — desktop mouse & keyboard restored",
        (false, false) => return,
    };
    tokio::spawn(async move {
        crate::notification::dbus_sender::send_desktop_alert("Singularity Remote Input", body, dropped).await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use crate::display::backend::test_support::FakeDisplayBackend;
    use crate::display::DisplayServerKind;

    #[tokio::test]
    async fn lifecycle_pause_signal_stops_event_pump() {
        let hub = ScrcpyControlHub::new();
        let (client, _server) = tokio::io::duplex(2048);
        let _w = hub.attach_writer(client).await;
        let display = Arc::new(FakeDisplayBackend::new(DisplayServerKind::Wayland));
        let mgr = InputManager::new(Arc::clone(&hub), display, false);
        let (_ev_tx, ev_rx) = mpsc::unbounded_channel();
        let (tx, rx) = watch::channel(SessionSnapshot {
            serial: Some("s".into()), phase: SessionPhase::Connected, generation: 1,
        });

        let task = tokio::spawn(run_event_pump(Arc::clone(&mgr), 1, ev_rx, Some(rx)));
        tx.send(SessionSnapshot {
            serial: Some("s".into()), phase: SessionPhase::Paused(PauseReason::TransientLinkLoss), generation: 1,
        }).unwrap();
        tokio::time::timeout(Duration::from_secs(1), task).await.unwrap().unwrap();
        assert!(!mgr.is_active());
    }
}
