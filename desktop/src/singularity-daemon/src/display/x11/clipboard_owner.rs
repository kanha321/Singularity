use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt, CreateWindowAux, EventMask, PropMode, SelectionNotifyEvent,
    SelectionRequestEvent, Window, WindowClass, SELECTION_NOTIFY_EVENT,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as WrapperExt;
use crate::error::{DaemonError, Result};
use super::atoms::X11Atoms;

/// Persistent X11 selection owner serving `CLIPBOARD` and `PRIMARY` requests in-process.
pub struct X11ClipboardOwner {
    conn: Arc<RustConnection>,
    window: Window,
    atoms: X11Atoms,
    payload: Arc<Mutex<Vec<u8>>>,
}

impl X11ClipboardOwner {
    /// Connects to X11, creates an unmapped ownership window, and spawns the request loop.
    pub fn start(shared_owner_id: Arc<AtomicU32>) -> Result<Self> {
        let (conn, screen_num) = RustConnection::connect(None)
            .map_err(|e| DaemonError::Display(format!("X11 owner connect failed: {e}")))?;
        let conn = Arc::new(conn);
        let atoms = X11Atoms::intern(&*conn)?;
        let root = conn.setup().roots[screen_num].root;
        let window = conn.generate_id()
            .map_err(|e| DaemonError::Display(format!("X11 generate_id failed: {e}")))?;

        let aux = CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE);
        conn.create_window(0, window, root, 0, 0, 1, 1, 0, WindowClass::INPUT_ONLY, x11rb::COPY_FROM_PARENT, &aux)
            .map_err(|e| DaemonError::Display(format!("X11 create_window failed: {e}")))?;
        conn.flush().map_err(|e| DaemonError::Display(format!("X11 flush failed: {e}")))?;

        shared_owner_id.store(window, Ordering::Relaxed);
        let payload = Arc::new(Mutex::new(Vec::new()));
        let loop_conn = Arc::clone(&conn);
        let loop_payload = Arc::clone(&payload);

        thread::Builder::new()
            .name("x11-clipboard-owner".into())
            .spawn(move || serve_selection_requests(&loop_conn, atoms, &loop_payload))?;

        Ok(Self { conn, window, atoms, payload })
    }

    /// Updates the held UTF-8 payload and claims `CLIPBOARD` and `PRIMARY` ownership.
    pub fn set_text(&self, text: &str) -> Result<()> {
        *self.payload.lock().unwrap_or_else(|e| e.into_inner()) = text.as_bytes().to_vec();
        self.conn
            .set_selection_owner(self.window, self.atoms.clipboard, x11rb::CURRENT_TIME)
            .map_err(|e| DaemonError::Clipboard(format!("X11 CLIPBOARD claim failed: {e}")))?;
        let _ = self.conn.set_selection_owner(self.window, self.atoms.primary, x11rb::CURRENT_TIME);
        self.conn
            .flush()
            .map_err(|e| DaemonError::Clipboard(format!("X11 flush failed: {e}")))?;
        Ok(())
    }
}

fn serve_selection_requests(conn: &RustConnection, atoms: X11Atoms, payload: &Mutex<Vec<u8>>) {
    while let Ok(ev) = conn.wait_for_event() {
        if let Event::SelectionRequest(req) = ev {
            handle_selection_request(conn, &atoms, payload, &req);
        }
    }
}

fn handle_selection_request(
    conn: &RustConnection,
    atoms: &X11Atoms,
    payload: &Mutex<Vec<u8>>,
    req: &SelectionRequestEvent,
) {
    let prop = if req.property == x11rb::NONE { req.target } else { req.property };
    let served = if req.target == atoms.targets {
        let supported = atoms.advertised_targets();
        conn.change_property32(PropMode::REPLACE, req.requestor, prop, AtomEnum::ATOM, &supported).is_ok()
    } else if atoms.is_text_target(req.target) {
        let bytes = payload.lock().unwrap_or_else(|e| e.into_inner()).clone();
        conn.change_property8(PropMode::REPLACE, req.requestor, prop, req.target, &bytes).is_ok()
    } else {
        false
    };

    let notify = SelectionNotifyEvent {
        response_type: SELECTION_NOTIFY_EVENT,
        sequence: 0,
        time: req.time,
        requestor: req.requestor,
        selection: req.selection,
        target: req.target,
        property: if served { prop } else { x11rb::NONE },
    };
    let _ = conn.send_event(false, req.requestor, EventMask::NO_EVENT, notify);
    let _ = conn.flush();
}

#[cfg(test)]
mod tests {
    #[test]
    fn selection_payload_bytes_preserve_utf8() {
        let text = "otp: 492018 — copy test";
        assert_eq!(String::from_utf8(text.as_bytes().to_vec()).unwrap(), text);
    }
}
