pub mod caelestia;
pub mod dms;
pub mod helpers;
pub mod hyprlock;
pub mod logind;
pub mod screensaver;
pub mod x11_locker;

use std::sync::Arc;
use crate::display::DisplayBackend;
use super::adapter::ShellAdapter;

pub use self::caelestia::CaelestiaAdapter;
pub use self::dms::DmsAdapter;
pub use self::hyprlock::HyprlockAdapter;
pub use self::logind::LogindAdapter;
pub use self::x11_locker::X11LockerAdapter;

/// Built-in desktop shell and locker adapter registry.
///
/// To add a new shell/DE adapter in the future:
/// 1. Implement `ShellAdapter` in `adapters/<my_shell>.rs` using `helpers` / `screensaver` / `display`.
/// 2. Register `Arc::new(MyShellAdapter::new(...))` below.
pub fn builtin_shell_adapters(display: Arc<dyn DisplayBackend>) -> Vec<Arc<dyn ShellAdapter>> {
    vec![
        Arc::new(CaelestiaAdapter),
        Arc::new(DmsAdapter),
        Arc::new(HyprlockAdapter::new(Arc::clone(&display))),
        Arc::new(X11LockerAdapter::new(Arc::clone(&display))),
        Arc::new(LogindAdapter::new(display)),
    ]
}
