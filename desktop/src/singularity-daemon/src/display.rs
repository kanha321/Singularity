pub mod adaptive;
pub mod backend;
pub mod detect;
pub mod mime;
pub mod wayland;
pub mod x11;

#[allow(unused_imports)]
pub use adaptive::AdaptiveDisplayBackend;
#[allow(unused_imports)]
pub use backend::{
    CapturedInputEvent, ClipboardCallback, ClipboardWatcherHandle, DisplayBackend,
    DisplayServerKind, InputCaptureHandle, InputEventCallback,
};
#[allow(unused_imports)]
pub use detect::resolve_display_backend;
