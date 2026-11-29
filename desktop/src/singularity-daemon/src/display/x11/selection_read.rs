use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, Property, Window};
use x11rb::protocol::Event;
use super::atoms::X11Atoms;

const MAX_CLIPBOARD_BYTES: usize = 4 * 1024 * 1024;
const SELECTION_WAIT_TIMEOUT: Duration = Duration::from_secs(2);

/// Reads plain text from an X11 selection across preferred UTF-8 and legacy text targets.
pub fn read_selection_text<C: Connection>(conn: &C, window: Window, atoms: &X11Atoms) -> Option<String> {
    for target in atoms.read_target_order() {
        if let Some(text) = request_single_target(conn, window, atoms, target) {
            if !text.is_empty() {
                return Some(text);
            }
        }
    }
    None
}

fn request_single_target<C: Connection>(
    conn: &C,
    window: Window,
    atoms: &X11Atoms,
    target: Atom,
) -> Option<String> {
    let _ = conn.delete_property(window, atoms.transfer_prop);
    conn.convert_selection(window, atoms.clipboard, target, atoms.transfer_prop, x11rb::CURRENT_TIME).ok()?;
    conn.flush().ok()?;

    let prop = wait_selection_notify(conn, window, atoms.clipboard, target)?;
    if prop == x11rb::NONE {
        return None;
    }

    let reply = conn
        .get_property(true, window, prop, AtomEnum::ANY, 0, (MAX_CLIPBOARD_BYTES / 4) as u32)
        .ok()?
        .reply()
        .ok()?;

    if reply.type_ == atoms.incr {
        return read_incr_property(conn, window, prop);
    }

    decode_text_bytes(&reply.value)
}

fn wait_selection_notify<C: Connection>(
    conn: &C,
    window: Window,
    selection: Atom,
    target: Atom,
) -> Option<Atom> {
    let deadline = Instant::now() + SELECTION_WAIT_TIMEOUT;
    while Instant::now() < deadline {
        match conn.poll_for_event() {
            Ok(Some(Event::SelectionNotify(ev)))
                if ev.requestor == window && ev.selection == selection && ev.target == target =>
            {
                return Some(ev.property);
            }
            Ok(Some(_)) => {}
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(_) => return None,
        }
    }
    None
}

fn read_incr_property<C: Connection>(conn: &C, window: Window, prop: Atom) -> Option<String> {
    let mut buffer = Vec::new();
    let deadline = Instant::now() + SELECTION_WAIT_TIMEOUT;
    while Instant::now() < deadline {
        match conn.poll_for_event() {
            Ok(Some(Event::PropertyNotify(ev))) if ev.window == window && ev.atom == prop && ev.state == Property::NEW_VALUE => {
                let chunk = conn.get_property(true, window, prop, AtomEnum::ANY, 0, 65_536).ok()?.reply().ok()?;
                if chunk.value.is_empty() {
                    return decode_text_bytes(&buffer);
                }
                if buffer.len() + chunk.value.len() > MAX_CLIPBOARD_BYTES {
                    return None;
                }
                buffer.extend_from_slice(&chunk.value);
            }
            Ok(Some(_)) => {}
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(_) => return None,
        }
    }
    None
}

/// Decodes raw X11 property bytes as UTF-8 text when valid and non-empty.
pub fn decode_text_bytes(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }
    Some(String::from_utf8_lossy(bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_text_bytes_handles_utf8_and_empty() {
        assert_eq!(decode_text_bytes(&[]), None);
        assert_eq!(decode_text_bytes("hello 🚀".as_bytes()).as_deref(), Some("hello 🚀"));
    }
}
