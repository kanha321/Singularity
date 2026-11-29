use std::sync::Arc;
use async_trait::async_trait;
use tokio::sync::Notify;
use crate::display::DisplayServerKind;
use crate::error::Result;

/// Extensible interface for desktop shells, window managers, and screen lockers.
///
/// To add support for a new shell or locker in the future:
/// 1. Implement `ShellAdapter` in `lock_watcher/adapters/<my_shell>.rs`.
/// 2. Register it in `lock_watcher/adapters.rs` inside `builtin_shell_adapters()`.
#[async_trait]
pub trait ShellAdapter: Send + Sync {
    /// Canonical identifier used in logs and `--shell <name>` CLI overrides.
    fn name(&self) -> &'static str;

    /// Display server protocol(s) compatible with this shell or locker.
    fn supported_displays(&self) -> &'static [DisplayServerKind];

    /// Detection precedence when multiple adapters match (e.g., 100 = shell IPC, 70 = locker, 10 = fallback).
    fn priority(&self) -> u8 {
        50
    }

    /// Probes whether this shell or locker is active in the current desktop session.
    async fn is_available(&self) -> bool;

    /// Queries whether the screen is currently locked.
    async fn is_locked(&self) -> bool;

    /// Commands the shell or locker to lock the screen.
    async fn lock(&self) -> Result<()>;

    /// Commands the shell or locker to unlock the screen.
    async fn unlock(&self) -> Result<()>;

    /// Inhibits desktop idle / screen blanking / automatic lock.
    async fn inhibit_idle(&self) -> Result<()> {
        Ok(())
    }

    /// Releases idle inhibition, re-enabling normal timeout behavior.
    async fn uninhibit_idle(&self) -> Result<()> {
        Ok(())
    }

    /// Optional real-time lock-state event stream (e.g. D-Bus `ActiveChanged` signal).
    fn start_event_listener(&self, _notify: Arc<Notify>) -> Option<tokio::task::JoinHandle<()>> {
        None
    }
}

#[cfg(test)]
pub mod test_support {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Configurable offline mock implementing [`ShellAdapter`] for unit tests.
    pub struct FakeShellAdapter {
        pub adapter_name: &'static str,
        pub displays: &'static [DisplayServerKind],
        pub prio: u8,
        pub available: bool,
        pub locked: AtomicBool,
        pub inhibited: AtomicBool,
    }

    impl FakeShellAdapter {
        pub fn new(adapter_name: &'static str, displays: &'static [DisplayServerKind], prio: u8, available: bool) -> Self {
            Self {
                adapter_name,
                displays,
                prio,
                available,
                locked: AtomicBool::new(false),
                inhibited: AtomicBool::new(false),
            }
        }
    }

    #[async_trait]
    impl ShellAdapter for FakeShellAdapter {
        fn name(&self) -> &'static str { self.adapter_name }
        fn supported_displays(&self) -> &'static [DisplayServerKind] { self.displays }
        fn priority(&self) -> u8 { self.prio }
        async fn is_available(&self) -> bool { self.available }
        async fn is_locked(&self) -> bool { self.locked.load(Ordering::Relaxed) }
        async fn lock(&self) -> Result<()> { self.locked.store(true, Ordering::Relaxed); Ok(()) }
        async fn unlock(&self) -> Result<()> { self.locked.store(false, Ordering::Relaxed); Ok(()) }
        async fn inhibit_idle(&self) -> Result<()> { self.inhibited.store(true, Ordering::Relaxed); Ok(()) }
        async fn uninhibit_idle(&self) -> Result<()> { self.inhibited.store(false, Ordering::Relaxed); Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fake_shell_adapter_tracks_lock_and_inhibit_state() {
        let adapter = test_support::FakeShellAdapter::new("mock", &[DisplayServerKind::Wayland, DisplayServerKind::X11], 80, true);
        assert_eq!(adapter.name(), "mock");
        assert_eq!(adapter.priority(), 80);
        assert!(adapter.is_available().await);
        assert!(adapter.lock().await.is_ok());
        assert!(adapter.is_locked().await);
        assert!(adapter.unlock().await.is_ok());
        assert!(!adapter.is_locked().await);
    }
}
