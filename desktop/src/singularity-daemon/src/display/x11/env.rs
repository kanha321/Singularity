use std::path::PathBuf;

/// Selects the highest-numbered active X11 display string (e.g., `"X0"` -> `":0"`) from socket names.
pub fn parse_x11_display_from_sockets(entries: &[String]) -> Option<String> {
    let mut nums: Vec<u32> = entries
        .iter()
        .filter_map(|name| name.strip_prefix('X')?.parse::<u32>().ok())
        .collect();
    nums.sort_unstable();
    nums.first().map(|n| format!(":{n}"))
}

/// Ensures `DISPLAY` and `XAUTHORITY` are populated when the daemon starts outside an interactive shell.
pub fn ensure_x11_env() {
    let has_display = std::env::var("DISPLAY").map(|d| !d.trim().is_empty()).unwrap_or(false);
    if !has_display {
        if let Ok(read_dir) = std::fs::read_dir("/tmp/.X11-unix") {
            let names: Vec<String> = read_dir
                .flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .collect();
            if let Some(dpy) = parse_x11_display_from_sockets(&names) {
                tracing::info!(target: "x11", display = %dpy, "Auto-detected active X11 display");
                std::env::set_var("DISPLAY", dpy);
            }
        }
    }

    let has_xauth = std::env::var("XAUTHORITY").map(|x| !x.trim().is_empty()).unwrap_or(false);
    if !has_xauth {
        if let Some(home) = dirs::home_dir() {
            let candidate: PathBuf = home.join(".Xauthority");
            if candidate.exists() {
                std::env::set_var("XAUTHORITY", candidate);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_x11_display_from_sockets_picks_lowest_numeric_display() {
        let entries = vec!["random".into(), "X1".into(), "X0".into(), "X0-lock".into()];
        assert_eq!(parse_x11_display_from_sockets(&entries).as_deref(), Some(":0"));
    }

    #[test]
    fn parse_x11_display_from_sockets_returns_none_when_empty() {
        assert_eq!(parse_x11_display_from_sockets(&["foo".into()]), None);
    }
}
