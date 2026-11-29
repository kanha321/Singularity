use singularity_protocol::{NotificationButton, PhoneNotification};

const INTENT_ANCHORS: &[&str] = &[
    "otp", "one-time", "one time", "verification", "verify code",
    "security code", "auth code", "authentication code", "passcode",
    "2fa", "login code", "sign-in code", "use code", "is your code", "pin is",
];
const PROXIMITY_ANCHORS: &[&str] = &[
    "otp", "code", "passcode", "pin", "2fa", "verification", "security", "auth",
];

fn floor_char(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) { idx -= 1; }
    idx
}

fn ceil_char(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx < s.len() && !s.is_char_boundary(idx) { idx += 1; }
    idx
}

fn action_copy_codes(actions: &[NotificationButton]) -> Vec<String> {
    let mut out = Vec::new();
    for btn in actions {
        let lower = btn.label.trim().to_ascii_lowercase();
        if !lower.starts_with("copy") { continue; }
        let mut i = 0;
        let b = btn.label.as_bytes();
        while i < b.len() {
            if b[i].is_ascii_digit() {
                let mut j = i;
                while j < b.len() && b[j].is_ascii_digit() { j += 1; }
                if (4..=8).contains(&(j - i)) { out.push(btn.label[i..j].to_string()); }
                i = j;
            } else { i += 1; }
        }
    }
    out
}

fn is_disqualified(combined: &str, lower: &str, start: usize, end: usize, token: &str) -> bool {
    if let Some(ch) = combined[..start].chars().next_back() {
        if matches!(ch, '#' | '+' | '-' | ':' | '/' | '.') { return true; }
    }
    let left_trim = combined[..start].trim_end();
    if left_trim.chars().next_back().is_some_and(|c| matches!(c, '$' | '₹' | '€' | '£')) {
        return true;
    }
    let left_lower = left_trim.to_ascii_lowercase();
    let left_word = left_lower.split(|c: char| !c.is_ascii_alphanumeric() && c != '/').next_back().unwrap_or("");
    if left_lower.ends_with("rs.") || matches!(left_word, "rs" | "inr" | "usd" | "eur" | "gbp" | "acct" | "a/c" | "card" | "ref" | "txn" | "order" | "xx" | "xxx" | "xxxx") {
        return true;
    }
    if combined[end..].chars().next().is_some_and(|c| matches!(c, ':' | '/' | '.' | '%' | '-')) {
        return true;
    }
    let right_lower = combined[end..].trim_start().to_ascii_lowercase();
    let right_word = right_lower.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
    if matches!(right_word, "min" | "mins" | "minute" | "minutes" | "sec" | "secs" | "second" | "seconds" | "hr" | "hrs" | "hour" | "hours" | "kb" | "mb" | "gb") {
        return true;
    }
    if token.len() == 4 && token.parse::<u16>().is_ok_and(|y| (1990..=2039).contains(&y)) {
        let lw = &lower[floor_char(lower, start.saturating_sub(20))..start];
        return !lw.contains("otp") && !lw.contains("code") && !lw.contains("pin");
    }
    false
}

fn len_bonus(len: usize) -> i32 {
    match len { 6 => 15, 4 | 8 => 10, _ => 5 }
}

fn score_candidate(lower: &str, start: usize, end: usize, token: &str, google_g: bool, action_codes: &[String]) -> i32 {
    let mut score = if google_g { 55 } else { 0 };
    let left_win = &lower[floor_char(lower, start.saturating_sub(28))..start];
    if PROXIMITY_ANCHORS.iter().any(|k| left_win.contains(k)) { score += 50; }
    let right_win = &lower[end..ceil_char(lower, end + 36)];
    if (right_win.contains("is your") || right_win.contains("is the")) && ["code", "otp", "pin", "passcode"].iter().any(|k| right_win.contains(k)) {
        score += 45;
    }
    if action_codes.iter().any(|c| c == token) { score += 40; }
    score += len_bonus(token.len());
    if ["debited", "credited", "ending", "order", "paid", "balance"].iter().any(|w| left_win.contains(w))
        && !left_win.contains("otp") && !left_win.contains("code") {
        score -= 30;
    }
    score
}

/// Extracts an OTP substring from a phone notification using multi-signal scoring.
pub fn extract_otp(notif: &PhoneNotification) -> Option<String> {
    let action_codes = action_copy_codes(&notif.actions);
    let combined = format!("{} {}", notif.title, notif.text);
    let lower = combined.to_ascii_lowercase();
    let b = combined.as_bytes();
    let mut best: Option<(i32, String)> = None;
    let mut has_g = false;
    let mut candidates = Vec::new();
    let mut i = 0;

    while i < b.len() {
        let left_bound = i == 0 || !b[i - 1].is_ascii_alphanumeric();
        if left_bound && i + 8 <= b.len() && matches!(b[i], b'G' | b'g') && b[i + 1] == b'-'
            && b[i + 2..i + 8].iter().all(u8::is_ascii_digit) && (i + 8 == b.len() || !b[i + 8].is_ascii_alphanumeric()) {
            has_g = true;
            candidates.push((combined[i + 2..i + 8].to_string(), i, i + 8, true));
            i += 8;
            continue;
        }
        if left_bound && i + 7 <= b.len() && b[i..i + 3].iter().all(u8::is_ascii_digit) && b[i + 3] == b'-'
            && b[i + 4..i + 7].iter().all(u8::is_ascii_digit) && (i + 7 == b.len() || !b[i + 7].is_ascii_alphanumeric()) {
            candidates.push((format!("{}{}", &combined[i..i + 3], &combined[i + 4..i + 7]), i, i + 7, false));
            i += 7;
            continue;
        }
        if left_bound && b[i].is_ascii_alphanumeric() {
            let mut j = i;
            while j < b.len() && b[j].is_ascii_alphanumeric() { j += 1; }
            let tok = &combined[i..j];
            let all_digits = tok.bytes().all(|c| c.is_ascii_digit()) && (4..=8).contains(&tok.len());
            let left_trim = lower[..i].trim_end();
            let direct_anchor = ["otp:", "otp is", "code:", "code is"].iter().any(|p| left_trim.ends_with(p));
            let alpha_otp = direct_anchor && (5..=8).contains(&tok.len())
                && tok.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                && tok.bytes().filter(u8::is_ascii_digit).count() >= 2;
            if (all_digits || alpha_otp) && !is_disqualified(&combined, &lower, i, j, tok) {
                candidates.push((tok.to_string(), i, j, false));
            }
            i = j;
            continue;
        }
        i += 1;
    }

    if !notif.is_sensitive && action_codes.is_empty() && !has_g && !INTENT_ANCHORS.iter().any(|a| lower.contains(a)) {
        return None;
    }
    for (tok, start, end, g) in candidates {
        let sc = score_candidate(&lower, start, end, &tok, g, &action_codes);
        if sc >= 45 && best.as_ref().is_none_or(|(b_sc, _)| sc > *b_sc) {
            best = Some((sc, tok));
        }
    }
    best.map(|(_, c)| c).or_else(|| action_codes.into_iter().next())
}

#[cfg(test)]
mod tests {
    use super::*;
    use singularity_protocol::NotificationButton;

    fn make_notif(title: &str, text: &str, sensitive: bool, actions: Vec<&str>) -> PhoneNotification {
        PhoneNotification {
            id: "test-1".into(),
            package_name: "com.google.android.apps.messaging".into(),
            app_name: "Messages".into(),
            title: title.into(),
            text: text.into(),
            timestamp: 1,
            is_sensitive: sensitive,
            actions: actions
                .into_iter()
                .enumerate()
                .map(|(i, l)| NotificationButton {
                    action_id: format!("action_{i}"),
                    label: l.into(),
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn extract_otp_selects_code_amid_bank_amounts_and_account_numbers() {
        let n = make_notif(
            "HDFC Bank",
            "Acct XX4821 debited ₹1500. Use OTP 749201 within 10 mins.",
            true,
            vec![],
        );
        assert_eq!(extract_otp(&n).as_deref(), Some("749201"));
    }

    #[test]
    fn extract_otp_handles_google_prefix_github_leading_code_and_hyphenated_code() {
        let google = make_notif("Google", "G-582910 is your Google verification code.", false, vec![]);
        assert_eq!(extract_otp(&google).as_deref(), Some("582910"));

        let github = make_notif("GitHub", "582910 is your GitHub verification code.", false, vec![]);
        assert_eq!(extract_otp(&github).as_deref(), Some("582910"));

        let discord = make_notif("Discord", "123-456 is your security code.", false, vec![]);
        assert_eq!(extract_otp(&discord).as_deref(), Some("123456"));
    }

    #[test]
    fn extract_otp_uses_copy_action_and_alphanumeric_code_after_anchor() {
        let btn = make_notif("Messages", "Tap to copy your code", true, vec!["Copy \"492018\""]);
        assert_eq!(extract_otp(&btn).as_deref(), Some("492018"));

        let alpha = make_notif("Portal", "Your OTP: AB1290 for sign-in", false, vec![]);
        assert_eq!(extract_otp(&alpha).as_deref(), Some("AB1290"));
    }

    #[test]
    fn extract_otp_rejects_non_otp_transactions_dates_and_order_numbers() {
        let bank = make_notif("HDFC", "Acct XX4821 debited Rs. 1500.00 Ref 991234", false, vec![]);
        assert_eq!(extract_otp(&bank), None);

        let date_phone = make_notif("Support", "Call +91 9876543210 at 12:30 on 30/11/2026", false, vec![]);
        assert_eq!(extract_otp(&date_phone), None);

        let order = make_notif("Amazon", "Order #48219 shipped today", false, vec![]);
        assert_eq!(extract_otp(&order), None);
    }
}
