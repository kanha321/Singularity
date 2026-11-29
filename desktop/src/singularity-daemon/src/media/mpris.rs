use std::collections::HashMap;
use singularity_protocol::{MediaAction, MediaState};
use zbus::zvariant::{ObjectPath, OwnedValue};
use zbus::{Connection, Proxy};
use super::mpris_parser::{extract_track_id, parse_mpris_properties};

const MPRIS_PREFIX: &str = "org.mpris.MediaPlayer2.";
const SELF_PLAYER: &str = "org.mpris.MediaPlayer2.singularity";
const MPRIS_PATH: &str = "/org/mpris/MediaPlayer2";
const MPRIS_PLAYER_IFACE: &str = "org.mpris.MediaPlayer2.Player";
const DBUS_PROPS_IFACE: &str = "org.freedesktop.DBus.Properties";

/// Lists active external MPRIS2 players on the user D-Bus session via `zbus`.
pub async fn list_players() -> Vec<String> {
    let Ok(conn) = Connection::session().await else { return Vec::new(); };
    let Ok(proxy) = Proxy::new(&conn, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus").await else {
        return Vec::new();
    };
    let names: Vec<String> = proxy.call("ListNames", &()).await.unwrap_or_default();
    names
        .into_iter()
        .filter(|s| s.starts_with(MPRIS_PREFIX) && !s.starts_with(SELF_PLAYER))
        .collect()
}

/// Queries the currently playing (or paused fallback) MPRIS player state over `zbus`.
pub async fn get_active_media_state(host_ip: Option<&str>, port: u16) -> Option<MediaState> {
    let players = list_players().await;
    if players.is_empty() { return None; }
    let mut candidate = None;
    for player in players {
        if let Some(state) = query_player_state(&player, host_ip, port).await {
            if state.status == "Playing" {
                return Some(state);
            }
            if candidate.is_none() && state.status == "Paused" {
                candidate = Some(state);
            }
        }
    }
    candidate
}

async fn query_player_state(player: &str, host_ip: Option<&str>, port: u16) -> Option<MediaState> {
    let conn = Connection::session().await.ok()?;
    let proxy = Proxy::new(&conn, player, MPRIS_PATH, DBUS_PROPS_IFACE).await.ok()?;
    let props: HashMap<String, OwnedValue> = proxy.call("GetAll", &(MPRIS_PLAYER_IFACE,)).await.ok()?;
    parse_mpris_properties(player, &props, host_ip, port)
}

/// Dispatches transport or seek commands directly to an MPRIS player over `zbus`.
pub async fn execute_media_action(action: &MediaAction) {
    let Ok(conn) = Connection::session().await else { return; };
    if action.command == "seek" {
        if let Some(pos_ms) = action.position_ms {
            seek_player(&conn, &action.player, (pos_ms * 1000) as i64).await;
        }
        return;
    }
    let method = match action.command.as_str() {
        "play_pause" => "PlayPause",
        "play" => "Play",
        "pause" => "Pause",
        "next" => "Next",
        "previous" => "Previous",
        _ => return,
    };
    if let Ok(proxy) = Proxy::new(&conn, action.player.as_str(), MPRIS_PATH, MPRIS_PLAYER_IFACE).await {
        let _: std::result::Result<(), _> = proxy.call(method, &()).await;
    }
}

async fn seek_player(conn: &Connection, player: &str, pos_us: i64) {
    let track_id = get_track_id(conn, player).await
        .unwrap_or_else(|| "/org/mpris/MediaPlayer2/TrackList/NoTrack".to_string());
    let Ok(path) = ObjectPath::try_from(track_id.as_str()) else { return; };
    if let Ok(proxy) = Proxy::new(conn, player, MPRIS_PATH, MPRIS_PLAYER_IFACE).await {
        let _: std::result::Result<(), _> = proxy.call("SetPosition", &(path, pos_us)).await;
    }
}

async fn get_track_id(conn: &Connection, player: &str) -> Option<String> {
    let proxy = Proxy::new(conn, player, MPRIS_PATH, DBUS_PROPS_IFACE).await.ok()?;
    let val: OwnedValue = proxy.call("Get", &(MPRIS_PLAYER_IFACE, "Metadata")).await.ok()?;
    extract_track_id(&val)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn list_players_excludes_self_mpris_bus_name() {
        let players = list_players().await;
        assert!(players.iter().all(|p| !p.starts_with(SELF_PLAYER)));
    }
}
