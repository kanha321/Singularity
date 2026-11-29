use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::{Connection, Proxy};

const LOGIN1_DEST: &str = "org.freedesktop.login1";
const LOGIN1_PATH: &str = "/org/freedesktop/login1";
const LOGIN1_MANAGER: &str = "org.freedesktop.login1.Manager";
const LOGIN1_SESSION: &str = "org.freedesktop.login1.Session";
const LOGIN1_USER: &str = "org.freedesktop.login1.User";
const DBUS_PROPS: &str = "org.freedesktop.DBus.Properties";

/// Checks whether a binary exists as an executable in `$PATH` without spawning `which`.
pub async fn binary_exists(bin: &str) -> bool {
    crate::process::binary_exists(bin)
}

/// Checks `/proc` for an exact running process without spawning `pgrep`.
pub async fn process_running(name: &str) -> bool {
    crate::process::process_running(name)
}

/// Single-pass `/proc` check verifying whether any process in `names` is running.
pub async fn any_process_running(names: &[&str]) -> bool {
    crate::process::any_process_running(names)
}

/// Lists `(session_id, object_path)` pairs for active user seat sessions (`Class == "user"`).
pub async fn list_user_seat_sessions() -> Vec<(String, OwnedObjectPath)> {
    let Ok(conn) = Connection::system().await else { return Vec::new(); };
    let Ok(mgr) = Proxy::new(&conn, LOGIN1_DEST, LOGIN1_PATH, LOGIN1_MANAGER).await else { return Vec::new(); };
    let sessions: Vec<(String, u32, String, String, OwnedObjectPath)> =
        mgr.call("ListSessions", &()).await.unwrap_or_default();

    let mut out = Vec::new();
    for (id, _uid, _user, seat, path) in sessions {
        if seat.is_empty() {
            continue;
        }
        if let Ok(props) = Proxy::new(&conn, LOGIN1_DEST, path.as_str(), DBUS_PROPS).await {
            if let Ok(val) = props.call::<_, _, OwnedValue>("Get", &(LOGIN1_SESSION, "Class")).await {
                if let Ok(cls) = <&str>::try_from(&*val) {
                    if cls == "user" {
                        out.push((id, path));
                    }
                }
            }
        }
    }
    out
}

/// Resolves `(session_id, object_path)` for the active graphical user session via `org.freedesktop.login1`.
pub async fn resolve_active_session() -> Option<(String, OwnedObjectPath)> {
    let conn = Connection::system().await.ok()?;
    let mgr = Proxy::new(&conn, LOGIN1_DEST, LOGIN1_PATH, LOGIN1_MANAGER).await.ok()?;

    if let Ok(id) = std::env::var("XDG_SESSION_ID") {
        let trimmed = id.trim();
        if !trimmed.is_empty() {
            if let Ok(path) = mgr.call::<_, _, OwnedObjectPath>("GetSession", &(trimmed,)).await {
                return Some((trimmed.to_string(), path));
            }
        }
    }

    let uid = unsafe { libc::getuid() };
    if let Ok(user_path) = mgr.call::<_, _, OwnedObjectPath>("GetUser", &(uid,)).await {
        if let Ok(props) = Proxy::new(&conn, LOGIN1_DEST, user_path.as_str(), DBUS_PROPS).await {
            if let Ok(display_val) = props.call::<_, _, OwnedValue>("Get", &(LOGIN1_USER, "Display")).await {
                if let Ok((sid, spath)) = <(String, OwnedObjectPath)>::try_from(display_val) {
                    if !sid.is_empty() {
                        return Some((sid, spath));
                    }
                }
            }
        }
    }

    list_user_seat_sessions().await.into_iter().next()
}

/// Triggers `org.freedesktop.login1.Manager.LockSession` (falling back to session object).
pub async fn logind_lock_session() {
    let Some((id, _path)) = resolve_active_session().await else { return; };
    let Ok(conn) = Connection::system().await else { return; };
    if let Ok(mgr) = Proxy::new(&conn, LOGIN1_DEST, LOGIN1_PATH, LOGIN1_MANAGER).await {
        let _: std::result::Result<(), _> = mgr.call("LockSession", &(id.as_str(),)).await;
    }
}

/// Triggers `org.freedesktop.login1.Manager.UnlockSession`.
pub async fn logind_unlock_session() {
    let Some((id, _path)) = resolve_active_session().await else { return; };
    let Ok(conn) = Connection::system().await else { return; };
    if let Ok(mgr) = Proxy::new(&conn, LOGIN1_DEST, LOGIN1_PATH, LOGIN1_MANAGER).await {
        let _: std::result::Result<(), _> = mgr.call("UnlockSession", &(id.as_str(),)).await;
    }
}

/// Queries `org.freedesktop.login1.Session.LockedHint` over system D-Bus.
pub async fn logind_is_locked_hint() -> bool {
    let Some((_id, path)) = resolve_active_session().await else { return false; };
    let Ok(conn) = Connection::system().await else { return false; };
    let Ok(props) = Proxy::new(&conn, LOGIN1_DEST, path.as_str(), DBUS_PROPS).await else { return false; };
    let Ok(val) = props.call::<_, _, OwnedValue>("Get", &(LOGIN1_SESSION, "LockedHint")).await else {
        return false;
    };
    bool::try_from(&*val).unwrap_or(false)
}

/// Terminates all active user seat sessions (`logout`) via `org.freedesktop.login1.Manager.TerminateSession`.
pub async fn logind_terminate_user_sessions() {
    let Ok(conn) = Connection::system().await else { return; };
    let Ok(mgr) = Proxy::new(&conn, LOGIN1_DEST, LOGIN1_PATH, LOGIN1_MANAGER).await else { return; };
    for (id, _) in list_user_seat_sessions().await {
        let _: std::result::Result<(), _> = mgr.call("TerminateSession", &(id.as_str(),)).await;
    }
}

/// Invokes a system power action (`Reboot`, `PowerOff`, `Suspend`, `Hibernate`) via `org.freedesktop.login1.Manager`.
pub async fn logind_power_action(method: &str) {
    let Ok(conn) = Connection::system().await else { return; };
    if let Ok(mgr) = Proxy::new(&conn, LOGIN1_DEST, LOGIN1_PATH, LOGIN1_MANAGER).await {
        let _: std::result::Result<(), _> = mgr.call(method, &(true,)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn process_running_handles_missing_binary_cleanly() {
        assert!(!process_running("singularity_nonexistent_proc_xyz").await);
        assert!(!any_process_running(&["singularity_fake_a", "xfce4-screensaver-fake"]).await);
    }

    #[tokio::test]
    async fn resolve_active_session_does_not_panic() {
        let _ = resolve_active_session().await;
    }
}
