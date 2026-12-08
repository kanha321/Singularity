use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use wayland_client::{Connection, EventQueue, QueueHandle};
use crate::display::backend::{InputCaptureHandle, InputEventCallback};
use crate::error::{DaemonError, Result};
use super::input_dispatch::WaylandInputState;
use super::input_overlay::OverlaySurface;

pub struct WaylandCaptureHandle {
    stopped: Arc<AtomicBool>,
    wake_wr: Option<OwnedFd>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl InputCaptureHandle for WaylandCaptureHandle {
    fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        if let Some(fd) = &self.wake_wr {
            let byte = [1u8; 1];
            unsafe { libc::write(fd.as_raw_fd(), byte.as_ptr().cast(), 1); }
        }
    }
}

impl Drop for WaylandCaptureHandle {
    fn drop(&mut self) {
        self.stop();
        self.wake_wr.take();
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

fn create_stop_pipe() -> Result<(OwnedFd, OwnedFd)> {
    let mut fds = [0i32; 2];
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 {
        return Err(DaemonError::Clipboard("Failed creating input capture pipe".into()));
    }
    Ok(unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) })
}

fn map_configured_overlays(st: &mut WaylandInputState, qh: &QueueHandle<WaylandInputState>) -> Result<()> {
    let (Some(comp), Some(shm)) = (st.compositor.clone(), st.shm.clone()) else { return Ok(()); };
    let vp = st.viewporter.clone();
    for ov in &mut st.overlays {
        ov.map_transparent(&comp, &shm, vp.as_ref(), qh)?;
    }
    st.needs_remap = false;
    Ok(())
}

fn setup_wayland_overlay(on_event: InputEventCallback) -> Result<(Connection, EventQueue<WaylandInputState>, WaylandInputState, QueueHandle<WaylandInputState>)> {
    let conn = Connection::connect_to_env().map_err(|e| DaemonError::Clipboard(format!("Wayland connect failed: {e}")))?;
    let mut eq = conn.new_event_queue();
    let qh = eq.handle();
    let mut st = WaylandInputState::new(on_event);
    conn.display().get_registry(&qh, ());
    eq.roundtrip(&mut st).map_err(|e| DaemonError::Clipboard(format!("Wayland registry roundtrip failed: {e}")))?;
    // Second roundtrip delivers wl_seat::capabilities before creating surfaces.
    eq.roundtrip(&mut st).map_err(|e| DaemonError::Clipboard(format!("Wayland seat roundtrip failed: {e}")))?;

    let comp = st.compositor.as_ref().ok_or_else(|| DaemonError::Clipboard("Missing wl_compositor".into()))?.clone();
    let lshell = st.layer_shell.as_ref().ok_or_else(|| DaemonError::Clipboard("Compositor lacks zwlr_layer_shell_v1".into()))?.clone();
    st.ptr_constraints.as_ref().ok_or_else(|| DaemonError::Clipboard("Compositor lacks zwp_pointer_constraints_v1".into()))?;
    st.rel_mgr.as_ref().ok_or_else(|| DaemonError::Clipboard("Compositor lacks zwp_relative_pointer_manager_v1".into()))?;
    if st.shm.is_none() || st.seat.is_none() { return Err(DaemonError::Clipboard("Missing wl_shm or wl_seat".into())); }

    let targets: Vec<_> = if st.outputs.is_empty() { vec![None] } else { st.outputs.iter().cloned().map(Some).collect() };
    for out in targets {
        st.overlays.push(OverlaySurface::create(&comp, &lshell, out.as_ref(), &qh));
    }
    eq.roundtrip(&mut st).map_err(|e| DaemonError::Clipboard(format!("Layer surface configure failed: {e}")))?;
    map_configured_overlays(&mut st, &qh)?;
    eq.roundtrip(&mut st).map_err(|e| DaemonError::Clipboard(format!("Overlay map roundtrip failed: {e}")))?;
    st.engage_pointer_locks(&qh);
    let _ = conn.flush();
    Ok((conn, eq, st, qh))
}

fn run_event_loop(conn: Connection, mut eq: EventQueue<WaylandInputState>, mut st: WaylandInputState, qh: QueueHandle<WaylandInputState>, wake_rd: OwnedFd, stopped: Arc<AtomicBool>) {
    while !stopped.load(Ordering::SeqCst) && !st.exit_requested {
        let _ = eq.dispatch_pending(&mut st);
        if st.needs_remap {
            let _ = map_configured_overlays(&mut st, &qh);
            st.engage_pointer_locks(&qh);
        }
        let _ = conn.flush();
        let Some(guard) = eq.prepare_read() else { continue; };
        let wl_fd = guard.connection_fd().as_raw_fd();
        let mut pfds = [
            libc::pollfd { fd: wl_fd, events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: wake_rd.as_raw_fd(), events: libc::POLLIN, revents: 0 },
        ];
        if unsafe { libc::poll(pfds.as_mut_ptr(), 2, -1) } < 0 { drop(guard); break; }
        if pfds[1].revents != 0 || stopped.load(Ordering::SeqCst) { drop(guard); break; }
        if pfds[0].revents & libc::POLLIN != 0 {
            if guard.read().is_err() { break; }
            if eq.dispatch_pending(&mut st).is_err() { break; }
        }
    }
    if let Some((_, lp)) = st.active_lock.take() { lp.destroy(); }
    if let Some(rp) = st.rel_pointer.take() { rp.destroy(); }
    for ov in st.overlays.drain(..) { ov.destroy(); }
    let _ = conn.flush();
}

pub fn start_wayland_input_capture(on_event: InputEventCallback) -> Result<Box<dyn InputCaptureHandle>> {
    let (wake_rd, wake_wr) = create_stop_pipe()?;
    let stopped = Arc::new(AtomicBool::new(false));
    let stopped_t = Arc::clone(&stopped);
    let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<()>>(1);
    let thread = std::thread::Builder::new().name("singularity-wl-input".into()).spawn(move || {
        match setup_wayland_overlay(on_event) {
            Ok((conn, eq, st, qh)) => {
                let _ = ready_tx.send(Ok(()));
                run_event_loop(conn, eq, st, qh, wake_rd, stopped_t);
            }
            Err(e) => { let _ = ready_tx.send(Err(e)); }
        }
    }).map_err(|e| DaemonError::Clipboard(format!("Failed spawning Wayland capture thread: {e}")))?;

    match ready_rx.recv() {
        Ok(Ok(())) => Ok(Box::new(WaylandCaptureHandle { stopped, wake_wr: Some(wake_wr), thread: Some(thread) })),
        Ok(Err(e)) => { let _ = thread.join(); Err(e) }
        Err(_) => Err(DaemonError::Clipboard("Wayland capture thread terminated during init".into())),
    }
}
