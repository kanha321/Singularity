#![allow(dead_code)]

use crate::error::{DaemonError, Result};
use tokio::process::Command;

pub async fn set_sink_volume(sink_name: &str, volume_percent: u32) -> Result<()> {
    let vol_str = format!("{}%", volume_percent.min(150));
    let status = Command::new("pactl")
        .args(["set-sink-volume", sink_name, &vol_str])
        .status()
        .await
        .map_err(DaemonError::Io)?;
    if !status.success() {
        return Err(DaemonError::Storage(format!("Failed to set volume for {sink_name}")));
    }
    Ok(())
}

pub async fn set_sink_mute(sink_name: &str, mute: bool) -> Result<()> {
    let mute_str = if mute { "1" } else { "0" };
    let status = Command::new("pactl")
        .args(["set-sink-mute", sink_name, mute_str])
        .status()
        .await
        .map_err(DaemonError::Io)?;
    if !status.success() {
        return Err(DaemonError::Storage(format!("Failed to set mute for {sink_name}")));
    }
    Ok(())
}

pub async fn move_sink_input(input_id: u32, target_sink: &str) -> Result<()> {
    let status = Command::new("pactl")
        .args(["move-sink-input", &input_id.to_string(), target_sink])
        .status()
        .await
        .map_err(DaemonError::Io)?;
    if !status.success() {
        return Err(DaemonError::Storage(format!("Failed to move sink input {input_id} to {target_sink}")));
    }
    Ok(())
}

pub fn parse_scrcpy_sink_input_index(json_str: &str, pid: Option<u32>) -> Option<u32> {
    let array: Vec<serde_json::Value> = serde_json::from_str(json_str).ok()?;
    let mut fallback_without_pid = None;
    for item in array {
        let Some(props) = item.get("properties") else { continue };
        let is_scrcpy = props.get("application.name").and_then(|v| v.as_str()).is_some_and(|n| n.eq_ignore_ascii_case("scrcpy"));
        if !is_scrcpy { continue; }
        let idx = item.get("index").and_then(|v| v.as_u64()).map(|i| i as u32);
        match (pid, props.get("application.process.id")) {
            (None, _) => return idx,
            (Some(p), Some(serde_json::Value::String(s))) if s == &p.to_string() => return idx,
            (Some(p), Some(serde_json::Value::Number(n))) if n.as_u64() == Some(p as u64) => return idx,
            (Some(_), None) | (Some(_), Some(serde_json::Value::Null))
                if fallback_without_pid.is_none() => { fallback_without_pid = idx; }
            _ => {}
        }
    }
    fallback_without_pid
}

pub async fn find_scrcpy_sink_input(pid: Option<u32>) -> Option<u32> {
    let out = Command::new("pactl").args(["-f", "json", "list", "sink-inputs"]).output().await.ok()?;
    let json_str = String::from_utf8_lossy(&out.stdout);
    parse_scrcpy_sink_input_index(&json_str, pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_volume_clamp_logic() {
        let clamp = |v: u32| v.min(150);
        assert_eq!(clamp(200), 150);
        assert_eq!(clamp(80), 80);
    }

    #[test]
    fn test_parse_scrcpy_sink_input_index() {
        let sample = serde_json::json!([
            {
                "index": 42,
                "properties": {
                    "application.name": "firefox",
                    "application.process.id": "1234"
                }
            },
            {
                "index": 99,
                "properties": {
                    "application.name": "scrcpy",
                    "application.process.id": "5678"
                }
            }
        ]);
        assert_eq!(parse_scrcpy_sink_input_index(&sample.to_string(), Some(5678)), Some(99));
        assert_eq!(parse_scrcpy_sink_input_index(&sample.to_string(), Some(9999)), None);
        assert_eq!(parse_scrcpy_sink_input_index(&sample.to_string(), None), Some(99));

        let sample_num = serde_json::json!([{
            "index": 101,
            "properties": { "application.name": "scrcpy", "application.process.id": 7777 }
        }]);
        assert_eq!(parse_scrcpy_sink_input_index(&sample_num.to_string(), Some(7777)), Some(101));

        let pipewire_no_pid = serde_json::json!([{
            "index": 49277,
            "properties": { "application.name": "scrcpy", "node.loop.name": "SDLAudioP39" }
        }]);
        assert_eq!(parse_scrcpy_sink_input_index(&pipewire_no_pid.to_string(), Some(104787)), Some(49277));
    }
}
