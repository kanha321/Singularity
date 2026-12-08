use wayland_client::protocol::wl_pointer::{Axis, ButtonState};
use wayland_client::protocol::{
    wl_buffer::WlBuffer, wl_compositor::WlCompositor, wl_keyboard::{self, KeyState, WlKeyboard},
    wl_output::WlOutput, wl_pointer::{self, WlPointer}, wl_region::WlRegion,
    wl_registry::{self, WlRegistry}, wl_seat::{self, Capability, WlSeat}, wl_shm::WlShm,
    wl_shm_pool::WlShmPool, wl_surface::WlSurface,
};
use wayland_client::{delegate_noop, Connection, Dispatch, QueueHandle, WEnum};
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::{
    zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1,
    zwp_keyboard_shortcuts_inhibitor_v1::{self, ZwpKeyboardShortcutsInhibitorV1},
};
use wayland_protocols::wp::pointer_constraints::zv1::client::{
    zwp_locked_pointer_v1::{self, ZwpLockedPointerV1},
    zwp_pointer_constraints_v1::ZwpPointerConstraintsV1,
};
use wayland_protocols::wp::relative_pointer::zv1::client::{
    zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1,
    zwp_relative_pointer_v1::{self, ZwpRelativePointerV1},
};
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;
use crate::display::backend::{CapturedInputEvent, ChordAction};
use super::input_dispatch::WaylandInputState;

delegate_noop!(WaylandInputState: ignore WlCompositor);
delegate_noop!(WaylandInputState: ignore WlSurface);
delegate_noop!(WaylandInputState: ignore WlShm);
delegate_noop!(WaylandInputState: ignore WlShmPool);
delegate_noop!(WaylandInputState: ignore WlBuffer);
delegate_noop!(WaylandInputState: ignore WlRegion);
delegate_noop!(WaylandInputState: ignore WlOutput);
delegate_noop!(WaylandInputState: ignore ZwlrLayerShellV1);
delegate_noop!(WaylandInputState: ignore ZwpPointerConstraintsV1);
delegate_noop!(WaylandInputState: ignore ZwpRelativePointerManagerV1);
delegate_noop!(WaylandInputState: ignore ZwpKeyboardShortcutsInhibitManagerV1);
delegate_noop!(WaylandInputState: ignore WpViewporter);
delegate_noop!(WaylandInputState: ignore WpViewport);

impl Dispatch<WlRegistry, ()> for WaylandInputState {
    fn event(s: &mut Self, reg: &WlRegistry, ev: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = ev {
            match interface.as_str() {
                "wl_compositor" => s.compositor = Some(reg.bind(name, version.min(4), qh, ())),
                "wl_shm" => s.shm = Some(reg.bind(name, 1, qh, ())),
                "wl_seat" => s.seat = Some(reg.bind(name, version.min(8), qh, ())),
                "wl_output" => s.outputs.push(reg.bind(name, version.min(4), qh, ())),
                "zwlr_layer_shell_v1" => s.layer_shell = Some(reg.bind(name, version.min(2), qh, ())),
                "zwp_pointer_constraints_v1" => s.ptr_constraints = Some(reg.bind(name, 1, qh, ())),
                "zwp_relative_pointer_manager_v1" => s.rel_mgr = Some(reg.bind(name, 1, qh, ())),
                "zwp_keyboard_shortcuts_inhibit_manager_v1" => {
                    s.shortcuts_inhibit = Some(reg.bind(name, 1, qh, ()));
                }
                "wp_viewporter" => s.viewporter = Some(reg.bind(name, 1, qh, ())),
                _ => {}
            }
        }
    }
}

impl Dispatch<WlSeat, ()> for WaylandInputState {
    fn event(s: &mut Self, seat: &WlSeat, ev: wl_seat::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(caps) } = ev {
            if caps.contains(Capability::Keyboard) && s.keyboard.is_none() { s.keyboard = Some(seat.get_keyboard(qh, ())); }
            if caps.contains(Capability::Pointer) && s.pointer.is_none() { s.pointer = Some(seat.get_pointer(qh, ())); }
        }
    }
}

impl Dispatch<WlKeyboard, ()> for WaylandInputState {
    fn event(s: &mut Self, _: &WlKeyboard, ev: wl_keyboard::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match ev {
            wl_keyboard::Event::Enter { .. } => tracing::info!(target: "wl_input", "Keyboard focus entered overlay"),
            wl_keyboard::Event::Leave { .. } => tracing::warn!(target: "wl_input", "Keyboard focus left overlay"),
            wl_keyboard::Event::Key { key, state: WEnum::Value(st), .. } => {
                let pressed = st == KeyState::Pressed;
                match s.update_hotkey(key, pressed) {
                    ChordAction::Exit => {
                        s.exit_requested = true;
                        (s.on_event)(CapturedInputEvent::ExitRequested);
                    }
                    ChordAction::Swallow => {}
                    ChordAction::Pass => (s.on_event)(CapturedInputEvent::Key { evdev_code: key, pressed }),
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlPointer, ()> for WaylandInputState {
    fn event(s: &mut Self, ptr: &WlPointer, ev: wl_pointer::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        match ev {
            wl_pointer::Event::Enter { serial, surface, .. } => {
                ptr.set_cursor(serial, None, 0, 0);
                tracing::info!(target: "wl_input", "Pointer entered overlay; cursor hidden");
                s.pointer_surface = Some(surface);
                s.engage_pointer_locks(qh);
            }
            wl_pointer::Event::Leave { .. } => tracing::warn!(target: "wl_input", "Pointer left overlay"),
            wl_pointer::Event::Button { button, state: WEnum::Value(st), .. } => {
                (s.on_event)(CapturedInputEvent::MouseButton { linux_button: button, pressed: st == ButtonState::Pressed });
            }
            wl_pointer::Event::AxisValue120 { axis: WEnum::Value(ax), value120 } => match ax {
                Axis::VerticalScroll => s.v120 = Some(s.v120.unwrap_or(0) + value120),
                Axis::HorizontalScroll => s.h120 = Some(s.h120.unwrap_or(0) + value120),
                _ => {}
            },
            wl_pointer::Event::Axis { axis: WEnum::Value(ax), value, .. } => match ax {
                Axis::VerticalScroll => s.vpx += value,
                Axis::HorizontalScroll => s.hpx += value,
                _ => {}
            },
            wl_pointer::Event::Frame => s.flush_scroll_frame(),
            _ => {}
        }
    }
}

impl Dispatch<ZwpRelativePointerV1, ()> for WaylandInputState {
    fn event(s: &mut Self, _: &ZwpRelativePointerV1, ev: zwp_relative_pointer_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let zwp_relative_pointer_v1::Event::RelativeMotion { dx, dy, .. } = ev {
            if dx != 0.0 || dy != 0.0 { (s.on_event)(CapturedInputEvent::MouseMotion { dx, dy }); }
        }
    }
}

impl Dispatch<ZwpLockedPointerV1, ()> for WaylandInputState {
    fn event(_: &mut Self, _: &ZwpLockedPointerV1, ev: zwp_locked_pointer_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match ev {
            zwp_locked_pointer_v1::Event::Locked => tracing::info!(target: "wl_input", "Wayland pointer lock active"),
            zwp_locked_pointer_v1::Event::Unlocked => tracing::warn!(target: "wl_input", "Wayland pointer lock released"),
            _ => {}
        }
    }
}

impl Dispatch<ZwpKeyboardShortcutsInhibitorV1, ()> for WaylandInputState {
    fn event(_: &mut Self, _: &ZwpKeyboardShortcutsInhibitorV1, ev: zwp_keyboard_shortcuts_inhibitor_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match ev {
            zwp_keyboard_shortcuts_inhibitor_v1::Event::Active => tracing::info!(target: "wl_input", "Compositor keyboard shortcuts inhibited"),
            zwp_keyboard_shortcuts_inhibitor_v1::Event::Inactive => tracing::warn!(target: "wl_input", "Compositor keyboard shortcuts inhibitor inactive"),
            _ => {}
        }
    }
}
