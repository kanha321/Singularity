use std::path::Path;
use std::process::Command;

/// Check if the specified video device exists in /dev.
pub fn check_device_exists(device_path: &str) -> bool {
    Path::new(device_path).exists()
}

/// Resolves a V4L2 loopback device: prefers the requested path if it exists,
/// otherwise scans sysfs for any active virtual loopback device node.
pub fn resolve_v4l2_device(preferred: &str) -> Option<String> {
    if check_device_exists(preferred) {
        return Some(preferred.to_string());
    }

    if let Ok(entries) = std::fs::read_dir("/sys/class/video4linux") {
        for entry in entries.flatten() {
            if let Ok(target) = std::fs::read_link(entry.path()) {
                if target.to_string_lossy().contains("virtual") {
                    if let Some(name) = entry.file_name().to_str() {
                        let dev_path = format!("/dev/{}", name);
                        if check_device_exists(&dev_path) {
                            return Some(dev_path);
                        }
                    }
                }
            }
        }
    }
    None
}

/// Configure v4l2loopback flags (keep_format, sustain_framerate) to prevent drops during transitions.
pub fn ensure_v4l2_sustained(device_path: &str) {
    if check_device_exists(device_path) {
        let _ = Command::new("v4l2-ctl")
            .args(["-d", device_path, "-c", "keep_format=0", "-c", "sustain_framerate=1"])
            .output();
    }
}

/// Refresh hooks if needed. (WirePlumber monitors device nodes automatically without restart).
pub async fn refresh_wireplumber() {
    // No-op: restarting wireplumber kills active scrcpy pipewire/pulseaudio sinks and V4L2 probe handles.
}

/// Query how many processes currently have the V4L2 device open.
#[allow(dead_code)]
pub fn count_device_readers(device_path: &str) -> u32 {
    count_external_readers(device_path, &[])
}

/// Query how many external processes (excluding ignored PIDs) have the device open via `/proc`.
pub fn count_external_readers(device_path: &str, ignored_pids: &[u32]) -> u32 {
    crate::process::count_external_path_holders(device_path, ignored_pids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_device_exists_behavior() {
        assert!(check_device_exists("/dev/null"));
        assert!(!check_device_exists("/dev/non_existent_video_device_xyz"));
    }

    #[test]
    fn resolve_v4l2_device_fallback() {
        assert_eq!(resolve_v4l2_device("/dev/null"), Some("/dev/null".to_string()));
    }
}
