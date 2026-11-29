use std::sync::Arc;
use futures::StreamExt;
use tokio::sync::{Mutex, Notify};
use zbus::{Connection, Proxy};

const DEST: &str = "org.freedesktop.ScreenSaver";
const PATH: &str = "/org/freedesktop/ScreenSaver";

/// Manages a session-scoped D-Bus `org.freedesktop.ScreenSaver` idle inhibitor cookie.
///
/// Keeps the underlying `zbus::Connection` alive while inhibited so D-Bus automatically
/// releases the inhibitor if `singularity-daemon` exits unexpectedly.
#[derive(Default)]
pub struct ScreenSaverInhibitor {
    active: Mutex<Option<(Connection, u32)>>,
}

impl ScreenSaverInhibitor {
    pub fn new() -> Self {
        Self { active: Mutex::new(None) }
    }

    /// Acquires an idle-inhibit cookie via `org.freedesktop.ScreenSaver.Inhibit`.
    pub async fn inhibit(&self, app: &str, reason: &str) -> bool {
        let mut guard = self.active.lock().await;
        if guard.is_some() {
            return true;
        }
        let Ok(conn) = Connection::session().await else { return false; };
        let Ok(proxy) = Proxy::new(&conn, DEST, PATH, DEST).await else { return false; };
        let res: std::result::Result<u32, zbus::Error> = proxy.call("Inhibit", &(app, reason)).await;
        if let Ok(cookie) = res {
            *guard = Some((conn, cookie));
            return true;
        }
        false
    }

    /// Releases an active `org.freedesktop.ScreenSaver` inhibit cookie.
    pub async fn uninhibit(&self) {
        if let Some((conn, cookie)) = self.active.lock().await.take() {
            if let Ok(proxy) = Proxy::new(&conn, DEST, PATH, DEST).await {
                let _: std::result::Result<(), zbus::Error> = proxy.call("UnInhibit", &(cookie,)).await;
            }
        }
    }
}

/// Checks if a session service owns `org.freedesktop.ScreenSaver`.
pub async fn screensaver_has_owner() -> bool {
    let Ok(conn) = Connection::session().await else { return false; };
    let Ok(proxy) = Proxy::new(&conn, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus").await else {
        return false;
    };
    proxy.call::<_, _, bool>("NameHasOwner", &(DEST,)).await.unwrap_or(false)
}

/// Queries `org.freedesktop.ScreenSaver.GetActive`.
pub async fn screensaver_get_active() -> bool {
    let Ok(conn) = Connection::session().await else { return false; };
    let Ok(proxy) = Proxy::new(&conn, DEST, PATH, DEST).await else { return false; };
    proxy.call::<_, _, bool>("GetActive", &()).await.unwrap_or(false)
}

/// Calls `org.freedesktop.ScreenSaver.Lock`.
pub async fn screensaver_lock() -> bool {
    let Ok(conn) = Connection::session().await else { return false; };
    let Ok(proxy) = Proxy::new(&conn, DEST, PATH, DEST).await else { return false; };
    proxy.call::<_, _, ()>("Lock", &()).await.is_ok()
}

/// Calls `org.freedesktop.ScreenSaver.SetActive`.
pub async fn screensaver_set_active(active: bool) -> bool {
    let Ok(conn) = Connection::session().await else { return false; };
    let Ok(proxy) = Proxy::new(&conn, DEST, PATH, DEST).await else { return false; };
    proxy.call::<_, _, ()>("SetActive", &(active,)).await.is_ok()
}

/// Subscribes to D-Bus `org.freedesktop.ScreenSaver.ActiveChanged` to trigger instant lock refreshes.
pub fn spawn_screensaver_signal_listener(notify: Arc<Notify>) -> Option<tokio::task::JoinHandle<()>> {
    Some(tokio::spawn(async move {
        let Ok(conn) = Connection::session().await else { return; };
        let Ok(proxy) = Proxy::new(&conn, DEST, PATH, DEST).await else { return; };
        let Ok(mut stream) = proxy.receive_signal("ActiveChanged").await else { return; };
        while stream.next().await.is_some() {
            notify.notify_waiters();
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn screensaver_inhibitor_default_uninhibit_is_noop() {
        let inhibitor = ScreenSaverInhibitor::new();
        inhibitor.uninhibit().await;
        assert!(inhibitor.active.lock().await.is_none());
    }
}
