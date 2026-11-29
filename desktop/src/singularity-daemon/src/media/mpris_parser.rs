use std::collections::HashMap;
use singularity_protocol::MediaState;
use zbus::zvariant::{Dict, OwnedValue, Value};

/// Pure mapper decoding D-Bus `org.mpris.MediaPlayer2.Player` properties into [`MediaState`].
pub fn parse_mpris_properties(
    player: &str,
    props: &HashMap<String, OwnedValue>,
    host_ip: Option<&str>,
    port: u16,
) -> Option<MediaState> {
    let status = props.get("PlaybackStatus").and_then(|v| val_str(v))?.to_string();
    let pos_us = props.get("Position").and_then(|v| val_i64(v)).unwrap_or(0);
    let meta = props.get("Metadata").and_then(val_dict);

    let title = meta.as_ref().and_then(|m| dict_str(m, "xesam:title")).unwrap_or_default();
    if title.is_empty() && status == "Stopped" {
        return None;
    }

    let artist = meta.as_ref().and_then(|m| dict_artists(m, "xesam:artist")).unwrap_or_default();
    let album = meta.as_ref().and_then(|m| dict_str(m, "xesam:album")).unwrap_or_default();
    let len_us = meta.as_ref().and_then(|m| dict_i64(m, "mpris:length")).unwrap_or(0);
    let art_url = meta.as_ref().and_then(|m| dict_str(m, "mpris:artUrl")).map(|u| {
        if let Some(path) = u.strip_prefix("file://") {
            let host = host_ip.unwrap_or("127.0.0.1");
            format!("http://{}:{}/api/media/art?path={}", host, port, url_encode(path))
        } else {
            u
        }
    });

    Some(MediaState {
        player: player.to_string(),
        title, artist, album, art_url, art_base64: None, status,
        position_ms: (pos_us.max(0) / 1000) as u64,
        duration_ms: (len_us.max(0) / 1000) as u64,
        can_play: props.get("CanPlay").and_then(|v| val_bool(v)).unwrap_or(true),
        can_pause: props.get("CanPause").and_then(|v| val_bool(v)).unwrap_or(true),
        can_next: props.get("CanGoNext").and_then(|v| val_bool(v)).unwrap_or(false),
        can_prev: props.get("CanGoPrevious").and_then(|v| val_bool(v)).unwrap_or(false),
        can_seek: props.get("CanSeek").and_then(|v| val_bool(v)).unwrap_or(false),
    })
}

/// Extracts `mpris:trackid` from an owned `Metadata` D-Bus `a{sv}` value.
pub fn extract_track_id(val: &OwnedValue) -> Option<String> {
    let dict = val_dict(val)?;
    dict_str(dict, "mpris:trackid")
}

fn unwrap_val<'a>(v: &'a Value<'a>) -> &'a Value<'a> {
    match v {
        Value::Value(inner) => unwrap_val(inner),
        other => other,
    }
}

fn val_str<'a>(v: &'a Value<'a>) -> Option<&'a str> {
    match unwrap_val(v) {
        Value::Str(s) => Some(s.as_str()),
        Value::ObjectPath(p) => Some(p.as_str()),
        _ => None,
    }
}

fn val_i64(v: &Value<'_>) -> Option<i64> {
    match unwrap_val(v) {
        Value::I64(n) => Some(*n),
        Value::U64(n) => i64::try_from(*n).ok(),
        Value::I32(n) => Some(i64::from(*n)),
        Value::U32(n) => Some(i64::from(*n)),
        _ => None,
    }
}

fn val_bool(v: &Value<'_>) -> Option<bool> {
    match unwrap_val(v) {
        Value::Bool(b) => Some(*b),
        _ => None,
    }
}

fn val_dict<'a>(v: &'a OwnedValue) -> Option<&'a Dict<'a, 'a>> {
    match unwrap_val(v) {
        Value::Dict(d) => Some(d),
        _ => None,
    }
}

fn dict_str(dict: &Dict<'_, '_>, key: &str) -> Option<String> {
    let k = Value::from(key);
    let val: &Value<'_> = dict.get(&k).ok().flatten()?;
    val_str(val).map(str::to_string)
}

fn dict_i64(dict: &Dict<'_, '_>, key: &str) -> Option<i64> {
    let k = Value::from(key);
    let val: &Value<'_> = dict.get(&k).ok().flatten()?;
    val_i64(val)
}

fn dict_artists(dict: &Dict<'_, '_>, key: &str) -> Option<String> {
    let k = Value::from(key);
    let val: &Value<'_> = dict.get(&k).ok().flatten()?;
    match unwrap_val(val) {
        Value::Array(arr) => Some(arr.iter().filter_map(|i| val_str(i)).collect::<Vec<_>>().join(", ")),
        other => val_str(other).map(str::to_string),
    }
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' || b == b'/' {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_encode_encodes_spaces() {
        assert_eq!(url_encode("/tmp/hello world.png"), "/tmp/hello%20world.png");
    }

    #[test]
    fn parse_mpris_properties_decodes_metadata_u64_length_and_file_art() {
        let mut meta = HashMap::<&str, Value>::new();
        meta.insert("xesam:title", Value::from("Track One"));
        meta.insert("xesam:album", Value::from("Album A"));
        meta.insert("mpris:length", Value::U64(180_000_000));
        meta.insert("mpris:artUrl", Value::from("file:///tmp/my cover.jpg"));

        let mut props = HashMap::new();
        props.insert("PlaybackStatus".into(), OwnedValue::try_from(Value::from("Playing")).unwrap());
        props.insert("Position".into(), OwnedValue::try_from(Value::I64(42_000_000)).unwrap());
        props.insert("Metadata".into(), OwnedValue::try_from(Value::from(meta)).unwrap());

        let state = parse_mpris_properties("org.mpris.MediaPlayer2.spotify", &props, Some("10.0.0.1"), 8920).unwrap();
        assert_eq!(state.title, "Track One");
        assert_eq!(state.duration_ms, 180_000);
        assert_eq!(state.position_ms, 42_000);
        assert_eq!(state.art_url.as_deref(), Some("http://10.0.0.1:8920/api/media/art?path=/tmp/my%20cover.jpg"));
    }
}
