use std::sync::Arc;
use crate::display::{DisplayBackend, DisplayServerKind};
use super::adapter::ShellAdapter;
use super::adapters::{builtin_shell_adapters, LogindAdapter};

fn normalize_shell_alias(name: &str) -> &str {
    match name.trim().to_ascii_lowercase().as_str() {
        "universal" => "logind",
        "x11" => "x11_locker",
        other => {
            let _ = other;
            name.trim()
        }
    }
}

/// Pure selection logic across candidate [`ShellAdapter`]s, filtering by active [`DisplayServerKind`],
/// sorting by priority, and choosing the first active shell/locker.
pub async fn select_adapter_from_list(
    configured: Option<&str>,
    display_kind: DisplayServerKind,
    candidates: &[Arc<dyn ShellAdapter>],
) -> Option<Arc<dyn ShellAdapter>> {
    if let Some(target) = configured.map(normalize_shell_alias).filter(|s| !s.is_empty()) {
        if let Some(matched) = candidates.iter().find(|a| a.name().eq_ignore_ascii_case(target)) {
            return Some(Arc::clone(matched));
        }
        tracing::warn!(target: "lock_detector", requested = target, "Requested shell adapter not found; falling back to auto-detection");
    }

    let mut compatible: Vec<&Arc<dyn ShellAdapter>> = candidates
        .iter()
        .filter(|a| a.supported_displays().contains(&display_kind))
        .collect();
    compatible.sort_by_key(|a| std::cmp::Reverse(a.priority()));

    for candidate in compatible {
        if candidate.is_available().await {
            return Some(Arc::clone(candidate));
        }
    }
    None
}

/// Resolves the best active shell/locker adapter for `display`, honoring an optional CLI override.
pub async fn resolve_adapter(configured: Option<&str>, display: Arc<dyn DisplayBackend>) -> Arc<dyn ShellAdapter> {
    let candidates = builtin_shell_adapters(Arc::clone(&display));
    let selected = select_adapter_from_list(configured, display.kind(), &candidates)
        .await
        .unwrap_or_else(|| Arc::new(LogindAdapter::new(display)));

    tracing::info!(target: "lock_detector", shell = selected.name(), priority = selected.priority(), "Selected desktop shell adapter");
    selected
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::backend::test_support::FakeDisplayBackend;
    use super::super::adapter::test_support::FakeShellAdapter;

    #[tokio::test]
    async fn select_adapter_filters_by_display_server_and_picks_highest_priority() {
        let candidates: Vec<Arc<dyn ShellAdapter>> = vec![
            Arc::new(FakeShellAdapter::new("wayland_shell", &[DisplayServerKind::Wayland], 100, true)),
            Arc::new(FakeShellAdapter::new("x11_locker", &[DisplayServerKind::X11], 70, true)),
            Arc::new(FakeShellAdapter::new("logind", &[DisplayServerKind::Wayland, DisplayServerKind::X11], 10, true)),
        ];

        let x11 = select_adapter_from_list(None, DisplayServerKind::X11, &candidates).await.unwrap();
        assert_eq!(x11.name(), "x11_locker");

        let wayland = select_adapter_from_list(None, DisplayServerKind::Wayland, &candidates).await.unwrap();
        assert_eq!(wayland.name(), "wayland_shell");
    }

    #[tokio::test]
    async fn select_adapter_skips_unavailable_and_honors_explicit_alias() {
        let candidates: Vec<Arc<dyn ShellAdapter>> = vec![
            Arc::new(FakeShellAdapter::new("dms", &[DisplayServerKind::Wayland], 100, false)),
            Arc::new(FakeShellAdapter::new("x11_locker", &[DisplayServerKind::X11], 70, false)),
            Arc::new(FakeShellAdapter::new("logind", &[DisplayServerKind::Wayland, DisplayServerKind::X11], 10, true)),
        ];

        let wayland = select_adapter_from_list(None, DisplayServerKind::Wayland, &candidates).await.unwrap();
        assert_eq!(wayland.name(), "logind");

        let explicit = select_adapter_from_list(Some("x11"), DisplayServerKind::X11, &candidates).await.unwrap();
        assert_eq!(explicit.name(), "x11_locker");
    }

    #[tokio::test]
    async fn resolve_adapter_with_explicit_logind_works_for_both_displays() {
        let wayland = Arc::new(FakeDisplayBackend::new(DisplayServerKind::Wayland));
        let x11 = Arc::new(FakeDisplayBackend::new(DisplayServerKind::X11));
        assert_eq!(resolve_adapter(Some("logind"), wayland).await.name(), "logind");
        assert_eq!(resolve_adapter(Some("x11_locker"), x11).await.name(), "x11_locker");
    }
}
