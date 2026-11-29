use std::io::Read;
use std::time::Duration;
use wl_clipboard_rs::paste::{get_contents, ClipboardType, MimeType, Seat};
use wl_clipboard_rs::watch::Offer;
use crate::display::mime::candidate_text_targets;

/// Fallback helper that fetches clipboard text via `get_contents` with compositor roundtrip.
pub fn read_clipboard_fallback() -> Option<String> {
    match get_contents(ClipboardType::Regular, Seat::Unspecified, MimeType::Text) {
        Ok((mut reader, _)) => {
            let mut text = String::new();
            if reader.read_to_string(&mut text).is_ok() && !text.is_empty() {
                Some(text)
            } else {
                None
            }
        }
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
            Ok(mut reader) => {
                let mut content = String::new();
                if reader.read_to_string(&mut content).is_ok() && !content.is_empty() {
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
}
