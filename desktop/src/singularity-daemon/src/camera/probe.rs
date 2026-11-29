use std::collections::HashMap;
use std::sync::Mutex;
use singularity_protocol::{CameraLens, DiscoveredCamera};

static CAMERA_CACHE: Mutex<Option<HashMap<String, Vec<DiscoveredCamera>>>> = Mutex::new(None);

pub fn resolve_lens_id(cameras: &[DiscoveredCamera], lens: CameraLens) -> u32 {
    match lens {
        CameraLens::Custom(id) => id,
        CameraLens::Front => cameras.iter()
            .find(|c| c.facing == "front" && !c.is_logical)
            .or_else(|| cameras.iter().find(|c| c.facing == "front"))
            .map(|c| c.id).unwrap_or(1),
        CameraLens::Ultrawide => cameras.iter()
            .find(|c| c.facing == "back" && !c.is_logical && c.fov_degrees > 85.0)
            .or_else(|| cameras.iter().find(|c| c.facing == "back" && !c.is_logical && c.focal_length > 0.0 && c.focal_length <= 2.2))
            .or_else(|| cameras.iter().filter(|c| c.facing == "back" && !c.is_logical).nth(1))
            .map(|c| c.id)
            .unwrap_or_else(|| cameras.iter().find(|c| c.facing == "back").map(|c| c.id).unwrap_or(0)),
        CameraLens::Main => cameras.iter()
            .filter(|c| c.facing == "back" && !c.is_logical && (c.fov_degrees <= 85.0 || c.focal_length >= 2.5))
            .max_by_key(|c| c.resolution.0 * c.resolution.1)
            .or_else(|| cameras.iter().find(|c| c.facing == "back"))
            .map(|c| c.id).unwrap_or(0),
    }
}

/// Resolves cached cameras or falls back to `scrcpy --list-cameras` when ShellBridge yields none.
pub async fn probe_with_fallback(serial: &str, pre_discovered: &[DiscoveredCamera]) -> Vec<DiscoveredCamera> {
    if serial.is_empty() || serial == "auto" { return Vec::new(); }
    if !pre_discovered.is_empty() {
        if let Ok(mut guard) = CAMERA_CACHE.lock() {
            guard.get_or_insert_with(HashMap::new).insert(serial.to_string(), pre_discovered.to_vec());
        }
        return pre_discovered.to_vec();
    }
    if let Ok(guard) = CAMERA_CACHE.lock() {
        if let Some(cached) = guard.as_ref().and_then(|m| m.get(serial)) { return cached.clone(); }
    }
    let Ok(out) = tokio::process::Command::new("scrcpy")
        .args(["-s", serial, "--video-source=camera", "--list-cameras"]).output().await else { return Vec::new(); };
    let cameras = parse_scrcpy_fallback(&String::from_utf8_lossy(&out.stdout));
    if !cameras.is_empty() {
        if let Ok(mut guard) = CAMERA_CACHE.lock() { guard.get_or_insert_with(HashMap::new).insert(serial.to_string(), cameras.clone()); }
    }
    cameras
}

pub fn parse_scrcpy_fallback(output: &str) -> Vec<DiscoveredCamera> {
    output.lines().filter_map(|l| {
        let t = l.trim();
        if !t.starts_with("--camera-id=") { return None; }
        let id: u32 = t["--camera-id=".len()..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()?;
        let facing = if t.contains("front") { "front" } else { "back" }.to_string();
        let is_logical = t.contains("zoom-range=[0.");
        let res = t.split(['(', ')', ',', ' '])
            .find(|tok| tok.contains('x') && tok.replace('x', "").chars().all(|c| c.is_ascii_digit()))
            .and_then(|tok| {
                let (w, h) = tok.split_once('x')?;
                Some((w.parse().ok()?, h.parse().ok()?))
            }).unwrap_or((1920, 1080));
        Some(DiscoveredCamera { id, facing, resolution: res, focal_length: 0.0, fov_degrees: 0.0, is_logical })
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_cameras_with_fov() {
        let cams = vec![
            DiscoveredCamera { id: 0, facing: "back".into(), resolution: (4624, 3472), focal_length: 4.68, fov_degrees: 69.5, is_logical: false },
            DiscoveredCamera { id: 1, facing: "front".into(), resolution: (2304, 1728), focal_length: 3.26, fov_degrees: 70.5, is_logical: false },
            DiscoveredCamera { id: 2, facing: "back".into(), resolution: (3280, 2464), focal_length: 1.65, fov_degrees: 96.1, is_logical: false },
            DiscoveredCamera { id: 4, facing: "back".into(), resolution: (4624, 3472), focal_length: 4.68, fov_degrees: 69.5, is_logical: true },
        ];
        assert_eq!(resolve_lens_id(&cams, CameraLens::Main), 0);
        assert_eq!(resolve_lens_id(&cams, CameraLens::Front), 1);
        assert_eq!(resolve_lens_id(&cams, CameraLens::Ultrawide), 2);
    }
}
