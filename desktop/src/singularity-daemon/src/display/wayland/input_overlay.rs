use std::fs::File;
use std::io::Write;
use std::os::fd::AsFd;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_shm::{Format, WlShm};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1;
use wayland_protocols::wp::pointer_constraints::zv1::client::zwp_pointer_constraints_v1::Lifetime;
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    self, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1,
};
use crate::display::backend::CapturedInputEvent;
use crate::error::Result;
use super::input_dispatch::WaylandInputState;

pub(super) struct OverlaySurface {
    pub surface: WlSurface,
    pub layer_surface: ZwlrLayerSurfaceV1,
    pub viewport: Option<WpViewport>,
    pub buffer: Option<WlBuffer>,
    pub _shm_file: Option<File>,
    pub inhibitor: Option<ZwpKeyboardShortcutsInhibitorV1>,
    pub configured: Option<(u32, u32)>,
}

impl OverlaySurface {
    pub fn create(
        comp: &WlCompositor,
        lshell: &ZwlrLayerShellV1,
        output: Option<&WlOutput>,
        qh: &QueueHandle<WaylandInputState>,
    ) -> Self {
        let surface = comp.create_surface(qh, ());
        let layer_surface = lshell.get_layer_surface(&surface, output, Layer::Overlay, "singularity-input".into(), qh, ());
        layer_surface.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
        layer_surface.set_exclusive_zone(-1);
        layer_surface.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer_surface.set_size(0, 0);
        surface.commit();
        Self {
            surface, layer_surface, viewport: None, buffer: None, _shm_file: None,
            inhibitor: None, configured: None,
        }
    }

    pub fn map_transparent(
        &mut self,
        comp: &WlCompositor,
        shm: &WlShm,
        viewporter: Option<&WpViewporter>,
        qh: &QueueHandle<WaylandInputState>,
    ) -> Result<()> {
        let Some((w, h)) = self.configured else { return Ok(()); };
        let mut file = tempfile::tempfile()?;
        let (bw, bh) = if let Some(vp) = viewporter {
            file.write_all(&[0u8; 4])?;
            if self.viewport.is_none() { self.viewport = Some(vp.get_viewport(&self.surface, qh, ())); }
            if let Some(vp_obj) = &self.viewport { vp_obj.set_destination(w as i32, h as i32); }
            (1i32, 1i32)
        } else {
            file.set_len((w as u64) * (h as u64) * 4)?;
            (w as i32, h as i32)
        };
        let stride = bw * 4;
        let pool = shm.create_pool(file.as_fd(), stride * bh, qh, ());
        let buf = pool.create_buffer(0, bw, bh, stride, Format::Argb8888, qh, ());
        pool.destroy();
        let region = comp.create_region(qh, ());
        region.add(0, 0, w as i32, h as i32);
        self.surface.set_input_region(Some(&region));
        region.destroy();
        self.surface.attach(Some(&buf), 0, 0);
        self.surface.damage_buffer(0, 0, bw, bh);
        self.surface.commit();
        self.buffer = Some(buf);
        self._shm_file = Some(file);
        Ok(())
    }

    pub fn destroy(mut self) {
        if let Some(inh) = self.inhibitor.take() { inh.destroy(); }
        self.layer_surface.destroy();
        if let Some(vp) = self.viewport.take() { vp.destroy(); }
        self.surface.destroy();
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for WaylandInputState {
    fn event(s: &mut Self, lsurf: &ZwlrLayerSurfaceV1, ev: zwlr_layer_surface_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match ev {
            zwlr_layer_surface_v1::Event::Configure { serial, width, height } => {
                lsurf.ack_configure(serial);
                if let Some(ov) = s.overlays.iter_mut().find(|o| o.layer_surface.id() == lsurf.id()) {
                    let size = (width.max(1), height.max(1));
                    if ov.configured != Some(size) { s.needs_remap = true; }
                    ov.configured = Some(size);
                }
            }
            zwlr_layer_surface_v1::Event::Closed => {
                s.exit_requested = true;
                (s.on_event)(CapturedInputEvent::ExitRequested);
            }
            _ => {}
        }
    }
}

impl WaylandInputState {
    pub fn engage_pointer_locks(&mut self, qh: &QueueHandle<Self>) {
        if let (Some(mgr), Some(ptr)) = (&self.rel_mgr, &self.pointer) {
            if self.rel_pointer.is_none() { self.rel_pointer = Some(mgr.get_relative_pointer(ptr, qh, ())); }
        }
        for ov in &mut self.overlays {
            if ov.inhibitor.is_none() {
                if let (Some(mgr), Some(seat)) = (&self.shortcuts_inhibit, &self.seat) {
                    ov.inhibitor = Some(mgr.inhibit_shortcuts(&ov.surface, seat, qh, ()));
                }
            }
        }
        let Some(target) = self.pointer_surface.clone()
            .or_else(|| self.overlays.first().map(|o| o.surface.clone())) else { return; };
        let (Some(ptr), Some(c)) = (&self.pointer, &self.ptr_constraints) else { return; };
        if self.active_lock.as_ref().is_some_and(|(s, _)| s.id() == target.id()) { return; }
        if let Some((_, old)) = self.active_lock.take() { old.destroy(); }
        let lp = c.lock_pointer(&target, ptr, None, Lifetime::Persistent, qh, ());
        target.commit();
        self.active_lock = Some((target, lp));
    }
}
