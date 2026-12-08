use tokio::sync::watch;
use singularity_protocol::{PauseReason, SessionPhase};
use crate::transport::{AdbTransport, SystemAdbTransport};
use super::coordinator::SessionSnapshot;

/// Reactively establishes ADB reverse TCP forwarding on session connect or recovery from transient drop.
pub fn spawn_reverse_port_sync(mut session_rx: watch::Receiver<SessionSnapshot>, port: u16) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let adb = SystemAdbTransport;
        let mut applied_gen = 0u64;
        loop {
            let snap = session_rx.borrow_and_update().clone();
            if matches!(snap.phase, SessionPhase::Connected) && snap.generation != applied_gen {
                if let Some(serial) = snap.serial.as_deref() {
                    let _ = adb.reverse_tcp(serial, port).await;
                    applied_gen = snap.generation;
                }
            } else if matches!(snap.phase, SessionPhase::Paused(PauseReason::TransientLinkLoss) | SessionPhase::Disconnected) {
                applied_gen = 0;
            }
            if session_rx.changed().await.is_err() { break; }
        }
    })
}
