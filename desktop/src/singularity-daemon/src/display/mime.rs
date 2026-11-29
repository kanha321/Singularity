const PREFERRED_TEXT_MIMES: &[&str] = &[
    "text/plain;charset=utf-8",
    "text/plain",
    "UTF8_STRING",
    "TEXT",
    "STRING",
];

/// Orders available clipboard target/MIME names with UTF-8 plain text prioritized first.
pub fn candidate_text_targets(available: &[String]) -> Vec<&str> {
    let mut candidates = Vec::new();
    for preferred in PREFERRED_TEXT_MIMES {
        if let Some(found) = available.iter().find(|m| m.as_str() == *preferred) {
            candidates.push(found.as_str());
        }
    }
    for m in available {
        if m.starts_with("text/") && !candidates.contains(&m.as_str()) {
            candidates.push(m.as_str());
        }
    }
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidate_text_targets_prioritizes_utf8_charset() {
        let types = vec![
            "text/html".into(),
            "text/plain".into(),
            "text/plain;charset=utf-8".into(),
        ];
        assert_eq!(candidate_text_targets(&types), vec!["text/plain;charset=utf-8", "text/plain", "text/html"]);
    }

    #[test]
    fn candidate_text_targets_includes_legacy_x11_string_tokens() {
        let types = vec!["STRING".into(), "random/binary".into(), "UTF8_STRING".into()];
        assert_eq!(candidate_text_targets(&types), vec!["UTF8_STRING", "STRING"]);
    }

    #[test]
    fn candidate_text_targets_empty_when_no_text() {
        let types = vec!["image/png".into(), "application/octet-stream".into()];
        assert!(candidate_text_targets(&types).is_empty());
    }
}
