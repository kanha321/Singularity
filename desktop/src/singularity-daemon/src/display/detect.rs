use std::path::PathBuf;
use std::sync::Arc;
use super::backend::{DisplayBackend, DisplayServerKind};
use super::wayland::WaylandBackend;
use super::x11::X11Backend;

/// Pure display-server selection decision from explicit override, environment, and sockets.
///
/// Precedence prevents Xwayland sessions (where both `WAYLAND_DISPLAY` and `DISPLAY`
/// exist simultaneously) from mis-selecting X11.
pub fn detect_display_kind(
    configured: Option<&str>,
    xdg_session_type: Option<&str>,
    wayland_display: Option<&str>,
    has_wayland_socket: bool,
    x11_display: Option<&str>,
    has_x11_socket: bool,
) -> DisplayServerKind {
    if let Some(raw) = configured.map(str::trim).filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("auto")) {
        match raw.to_ascii_lowercase().as_str() {
            "x11" => return DisplayServerKind::X11,
            "wayland" => return DisplayServerKind::Wayland,
            _ => tracing::warn!(target: "display_detect", value = raw, "Unknown display override; falling back to auto-detection"),
        }
    }

    if let Some(session_type) = xdg_session_type.map(str::trim) {
        if session_type.eq_ignore_ascii_case("x11") {
            return DisplayServerKind::X11;
        }
        if session_type.eq_ignore_ascii_case("wayland") {
            return DisplayServerKind::Wayland;
        }
    }

    let has_wayland_env = wayland_display.map(|s| !s.trim().is_empty()).unwrap_or(false);
    if has_wayland_env || has_wayland_socket {
        return DisplayServerKind::Wayland;
    }

    let has_x11_env = x11_display.map(|s| !s.trim().is_empty()).unwrap_or(false);
    if has_x11_env || has_x11_socket {
        return DisplayServerKind::X11;
    }

    DisplayServerKind::Wayland
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

fn probe_wayland_socket() -> bool {
    let runtime_dir = non_empty_env("XDG_RUNTIME_DIR")
        .unwrap_or_else(|| format!("/run/user/{}", unsafe { libc::getuid() }));
    let Ok(entries) = std::fs::read_dir(PathBuf::from(runtime_dir)) else { return false; };
    entries.flatten().any(|e| {
        e.file_name().into_string().is_ok_and(|n| n.starts_with("wayland-") && !n.ends_with(".lock"))
    })
}

fn probe_x11_socket() -> bool {
    let Ok(entries) = std::fs::read_dir("/tmp/.X11-unix") else { return false; };
    entries.flatten().any(|e| {
        e.file_name().into_string().is_ok_and(|n| n.starts_with('X') && n[1..].chars().all(|c| c.is_ascii_digit()))
    })
}

/// Detects the active Linux display server and constructs the corresponding backend.
pub fn resolve_display_backend(configured: Option<&str>) -> Arc<dyn DisplayBackend> {
    let kind = detect_display_kind(
        configured,
        non_empty_env("XDG_SESSION_TYPE").as_deref(),
        non_empty_env("WAYLAND_DISPLAY").as_deref(),
        probe_wayland_socket(),
        non_empty_env("DISPLAY").as_deref(),
        probe_x11_socket(),
    );

    tracing::info!(target: "display_detect", display = %kind, "Selected active display backend");
    match kind {
        DisplayServerKind::Wayland => Arc::new(WaylandBackend::new()),
        DisplayServerKind::X11 => Arc::new(X11Backend::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_display_kind_honors_explicit_overrides() {
        assert_eq!(detect_display_kind(Some("x11"), Some("wayland"), Some("wayland-1"), true, Some(":0"), true), DisplayServerKind::X11);
        assert_eq!(detect_display_kind(Some("wayland"), Some("x11"), None, false, Some(":0"), true), DisplayServerKind::Wayland);
    }

    #[test]
    fn detect_display_kind_avoids_xwayland_false_positive() {
        assert_eq!(detect_display_kind(None, None, Some("wayland-1"), true, Some(":0"), true), DisplayServerKind::Wayland);
        assert_eq!(detect_display_kind(None, Some("wayland"), None, false, Some(":0"), true), DisplayServerKind::Wayland);
    }

    #[test]
    fn detect_display_kind_selects_x11_from_session_or_display() {
        assert_eq!(detect_display_kind(None, Some("x11"), None, false, None, false), DisplayServerKind::X11);
        assert_eq!(detect_display_kind(None, None, None, false, Some(":0"), false), DisplayServerKind::X11);
        assert_eq!(detect_display_kind(None, None, None, false, None, true), DisplayServerKind::X11);
    }

    #[test]
    fn detect_display_kind_prefers_wayland_when_nothing_set() {
        assert_eq!(detect_display_kind(Some("auto"), None, None, false, None, false), DisplayServerKind::Wayland);
    }
}
