use std::io::Read;
use std::time::Duration;
use wl_clipboard_rs::paste::{get_contents, ClipboardType, MimeType, Seat};
use wl_clipboard_rs::watch::Offer;
use crate::display::mime::candidate_text_targets;

const MAX_CLIPBOARD_BYTES: usize = 4 * 1024 * 1024;

/// Decodes raw clipboard pipe bytes as UTF-8 (lossy fallback for legacy X11 targets).
pub fn decode_clipboard_bytes(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }
    Some(String::from_utf8_lossy(bytes).into_owned())
}

fn read_capped_bytes<R: Read>(mut reader: R) -> Option<String> {
    let mut buf = Vec::new();
    let _ = reader.by_ref().take(MAX_CLIPBOARD_BYTES as u64).read_to_end(&mut buf).ok()?;
    decode_clipboard_bytes(&buf)
}

/// Fallback helper that fetches clipboard text via `get_contents` with compositor roundtrip.
pub fn read_clipboard_fallback() -> Option<String> {
    match get_contents(ClipboardType::Regular, Seat::Unspecified, MimeType::Text) {
        Ok((reader, _)) => read_capped_bytes(reader),
        Err(e) => {
            tracing::debug!(target: "wayland_reader", error = %e, "Fallback get_contents failed");
            None
        }
    }
}

/// Reads text from an active Wayland offer across candidate MIME types,
/// falling back to roundtrip-backed retrieval if the offer pipe was empty or racy.
pub fn extract_text_from_offer(offer: &mut Offer<'_>, mime_types: &[String]) -> Option<String> {
    for mime in candidate_text_targets(mime_types) {
        match offer.receive(mime) {
            Ok(reader) => {
                if let Some(content) = read_capped_bytes(reader) {
                    return Some(content);
                }
            }
            Err(e) => {
                tracing::debug!(target: "wayland_reader", mime = mime, error = %e, "Offer receive failed");
            }
        }
    }

    std::thread::sleep(Duration::from_millis(25));
    read_clipboard_fallback()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidate_text_targets_selects_utf8_for_wayland_offer() {
        let types = vec!["image/png".into(), "text/plain;charset=utf-8".into()];
        assert_eq!(candidate_text_targets(&types), vec!["text/plain;charset=utf-8"]);
    }

    #[test]
    fn decode_clipboard_bytes_handles_utf8_legacy_and_empty() {
        assert_eq!(decode_clipboard_bytes(&[]), None);
        assert_eq!(decode_clipboard_bytes(b"hello wayland").as_deref(), Some("hello wayland"));
        assert!(decode_clipboard_bytes(&[b'h', b'i', 0xff]).is_some());
    }
}
