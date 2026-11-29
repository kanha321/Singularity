use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt};
use crate::display::mime::candidate_text_targets;
use crate::error::{DaemonError, Result};

/// Interned X11 selection and clipboard MIME atoms.
#[derive(Debug, Clone, Copy)]
pub struct X11Atoms {
    pub clipboard: Atom,
    pub primary: Atom,
    pub targets: Atom,
    pub utf8_string: Atom,
    pub text_plain_utf8: Atom,
    pub text_plain: Atom,
    pub text: Atom,
    pub string: Atom,
    pub incr: Atom,
    pub transfer_prop: Atom,
}

impl X11Atoms {
    /// Interns all required clipboard atoms over an active X11 connection.
    pub fn intern<C: Connection>(conn: &C) -> Result<Self> {
        let names: &[&[u8]] = &[
            b"CLIPBOARD",
            b"TARGETS",
            b"UTF8_STRING",
            b"text/plain;charset=utf-8",
            b"text/plain",
            b"TEXT",
            b"INCR",
            b"SINGULARITY_CLIP_DATA",
        ];
        let cookies: Vec<_> = names
            .iter()
            .map(|n| conn.intern_atom(false, n))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| DaemonError::Display(format!("X11 intern_atom send failed: {e}")))?;

        let mut atoms = Vec::with_capacity(cookies.len());
        for c in cookies {
            let reply = c.reply().map_err(|e| DaemonError::Display(format!("X11 intern_atom reply failed: {e}")))?;
            atoms.push(reply.atom);
        }

        Ok(Self {
            clipboard: atoms[0],
            primary: AtomEnum::PRIMARY.into(),
            targets: atoms[1],
            utf8_string: atoms[2],
            text_plain_utf8: atoms[3],
            text_plain: atoms[4],
            text: atoms[5],
            string: AtomEnum::STRING.into(),
            incr: atoms[6],
            transfer_prop: atoms[7],
        })
    }

    /// Ordered UTF-8-first target atoms supported when reading from a foreign selection owner.
    pub fn read_target_order(&self) -> [Atom; 4] {
        [self.utf8_string, self.text_plain_utf8, self.text_plain, self.string]
    }

    /// All targets advertised when we own the X11 clipboard selection.
    pub fn advertised_targets(&self) -> [Atom; 6] {
        [self.targets, self.utf8_string, self.text_plain_utf8, self.text_plain, self.text, self.string]
    }

    /// Checks whether a requested target atom asks for UTF-8 / plain-text content.
    pub fn is_text_target(&self, target: Atom) -> bool {
        [self.utf8_string, self.text_plain_utf8, self.text_plain, self.text, self.string].contains(&target)
    }

    /// Resolves an ordered list of preferred MIME names to try first for a selection.
    #[allow(dead_code)]
    pub fn map_target_name(&self, mime: &str) -> Option<Atom> {
        match mime {
            "UTF8_STRING" => Some(self.utf8_string),
            "text/plain;charset=utf-8" => Some(self.text_plain_utf8),
            "text/plain" => Some(self.text_plain),
            "TEXT" => Some(self.text),
            "STRING" => Some(self.string),
            _ => None,
        }
    }

    /// Orders string MIME candidates using the shared display-agnostic helper.
    #[allow(dead_code)]
    pub fn ordered_candidates<'a>(&self, available: &'a [String]) -> Vec<&'a str> {
        candidate_text_targets(available)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_atoms() -> X11Atoms {
        X11Atoms {
            clipboard: 10,
            primary: 1,
            targets: 11,
            utf8_string: 12,
            text_plain_utf8: 13,
            text_plain: 14,
            text: 15,
            string: 31,
            incr: 16,
            transfer_prop: 17,
        }
    }

    #[test]
    fn read_target_order_puts_utf8_before_string() {
        let a = fake_atoms();
        assert_eq!(a.read_target_order(), [a.utf8_string, a.text_plain_utf8, a.text_plain, a.string]);
        assert!(a.is_text_target(a.utf8_string));
        assert!(!a.is_text_target(a.targets));
    }

    #[test]
    fn ordered_candidates_prefers_utf8_mime() {
        let a = fake_atoms();
        let types = vec!["STRING".into(), "text/plain;charset=utf-8".into()];
        assert_eq!(a.ordered_candidates(&types), vec!["text/plain;charset=utf-8", "STRING"]);
    }
}
