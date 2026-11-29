use tokio::sync::Mutex;
use x11rb::connection::Connection;
use x11rb::protocol::dpms::{self, DPMSMode};
use x11rb::protocol::screensaver;
use x11rb::protocol::xproto::{ConnectionExt, ScreenSaver};
use x11rb::rust_connection::RustConnection;
use crate::error::{DaemonError, Result};

/// Wakes X11 monitors cleanly via DPMS PowerLevel On and resets the X11 screen saver timer.
pub fn wake_x11_display() {
    super::env::ensure_x11_env();
    let Ok((conn, _)) = RustConnection::connect(None) else {
        return;
    };
    if dpms::get_version(&conn, 0, 0).is_ok_and(|c| c.reply().is_ok()) {
        let _ = dpms::force_level(&conn, DPMSMode::ON);
    }
    let _ = conn.force_screen_saver(ScreenSaver::RESET);
    let _ = conn.flush();
}

/// Controls X11 `ScreenSaverSuspend` by maintaining an open X11 connection while inhibited.
///
/// X11 automatically releases suspension when the connection closes or if the daemon exits.
pub async fn set_x11_idle_inhibit(slot: &Mutex<Option<RustConnection>>, enable: bool) -> Result<()> {
    let mut guard = slot.lock().await;
    if enable {
        if guard.is_some() {
            return Ok(());
        }
        let conn = tokio::task::spawn_blocking(open_inhibited_connection)
            .await
            .map_err(|e| DaemonError::Display(format!("X11 inhibit join error: {e}")))??;
        *guard = Some(conn);
    } else if let Some(conn) = guard.take() {
        let _ = tokio::task::spawn_blocking(move || {
            let _ = screensaver::suspend(&conn, 0);
            let _ = conn.flush();
        })
        .await;
    }
    Ok(())
}

fn open_inhibited_connection() -> Result<RustConnection> {
    super::env::ensure_x11_env();
    let (conn, _) = RustConnection::connect(None)
        .map_err(|e| DaemonError::Display(format!("X11 connect failed for idle inhibit: {e}")))?;
    screensaver::query_version(&conn, 1, 1)
        .map_err(|e| DaemonError::Display(format!("X11 ScreenSaver query_version failed: {e}")))?
        .reply()
        .map_err(|e| DaemonError::Display(format!("X11 ScreenSaver unavailable: {e}")))?;
    screensaver::suspend(&conn, 1)
        .map_err(|e| DaemonError::Display(format!("X11 ScreenSaverSuspend failed: {e}")))?;
    conn.flush()
        .map_err(|e| DaemonError::Display(format!("X11 flush failed: {e}")))?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn uninhibit_when_not_inhibited_is_noop() {
        let slot = Mutex::new(None);
        assert!(set_x11_idle_inhibit(&slot, false).await.is_ok());
    }
}
