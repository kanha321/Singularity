use wayland_client::protocol::{
    wl_compositor::WlCompositor, wl_keyboard::WlKeyboard, wl_output::WlOutput,
    wl_pointer::WlPointer, wl_seat::WlSeat, wl_shm::WlShm, wl_surface::WlSurface,
};
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1;
use wayland_protocols::wp::pointer_constraints::zv1::client::zwp_pointer_constraints_v1::ZwpPointerConstraintsV1;
use wayland_protocols::wp::relative_pointer::zv1::client::{
    zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1, zwp_relative_pointer_v1::ZwpRelativePointerV1,
};
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;
use crate::display::backend::{CapturedInputEvent, ChordAction, ExitChordDetector, InputEventCallback};
use super::input_overlay::OverlaySurface;

pub(super) struct WaylandInputState {
    pub compositor: Option<WlCompositor>,
    pub shm: Option<WlShm>,
    pub seat: Option<WlSeat>,
    pub outputs: Vec<WlOutput>,
    pub layer_shell: Option<ZwlrLayerShellV1>,
    pub ptr_constraints: Option<ZwpPointerConstraintsV1>,
    pub rel_mgr: Option<ZwpRelativePointerManagerV1>,
    pub shortcuts_inhibit: Option<ZwpKeyboardShortcutsInhibitManagerV1>,
    pub viewporter: Option<WpViewporter>,
    pub overlays: Vec<OverlaySurface>,
    pub pointer_surface: Option<WlSurface>,
    pub keyboard: Option<WlKeyboard>,
    pub pointer: Option<WlPointer>,
    pub rel_pointer: Option<ZwpRelativePointerV1>,
    pub active_lock: Option<(WlSurface, wayland_protocols::wp::pointer_constraints::zv1::client::zwp_locked_pointer_v1::ZwpLockedPointerV1)>,
    pub needs_remap: bool,
    pub exit_requested: bool,
    chord: ExitChordDetector,
    pub v120: Option<i32>,
    pub h120: Option<i32>,
    pub vpx: f64,
    pub hpx: f64,
    pub on_event: InputEventCallback,
}

impl WaylandInputState {
    pub fn new(on_event: InputEventCallback) -> Self {
        Self {
            compositor: None, shm: None, seat: None, outputs: Vec::new(),
            layer_shell: None, ptr_constraints: None, rel_mgr: None, shortcuts_inhibit: None,
            viewporter: None, overlays: Vec::new(), pointer_surface: None, keyboard: None, pointer: None,
            rel_pointer: None, active_lock: None, needs_remap: false, exit_requested: false,
            chord: ExitChordDetector::default(), v120: None, h120: None, vpx: 0.0, hpx: 0.0, on_event,
        }
    }

    pub fn update_hotkey(&mut self, evdev_code: u32, pressed: bool) -> ChordAction {
        self.chord.on_key(evdev_code, pressed)
    }

    pub fn flush_scroll_frame(&mut self) {
        let vscroll = self.v120.take().map_or(-self.vpx / 15.0, |v| -(v as f64) / 120.0);
        let hscroll = self.h120.take().map_or(self.hpx / 15.0, |h| (h as f64) / 120.0);
        self.vpx = 0.0;
        self.hpx = 0.0;
        if vscroll != 0.0 || hscroll != 0.0 {
            (self.on_event)(CapturedInputEvent::MouseScroll { hscroll, vscroll });
        }
    }
}
