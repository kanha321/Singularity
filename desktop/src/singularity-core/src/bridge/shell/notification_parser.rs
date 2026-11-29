fn extract_parenthesized_value(trimmed_line: &str, field: &str) -> Option<String> {
    let rest = trimmed_line.strip_prefix(field)?;
    if rest == "null" {
        return None;
    }
    let open = rest.find('(')?;
    let close = rest.rfind(')')?;
    if close <= open {
        return None;
    }
    let inner = rest[open + 1..close].trim();
    (!inner.is_empty()).then(|| inner.to_string())
}

/// Parses unredacted notification title and text from `dumpsys notification --noredact`.
pub fn parse_unredacted_notification(dumpsys: &str, target_key: &str) -> Option<(String, String)> {
    let key_colon = format!("key={target_key}:");
    let key_space = format!("key={target_key} ");
    let mut in_record = false;
    let mut title: Option<String> = None;
    let mut text: Option<String> = None;
    let mut big_text: Option<String> = None;

    for line in dumpsys.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("NotificationRecord(") {
            if in_record {
                break;
            }
            if trimmed.contains(&key_colon) || trimmed.contains(&key_space) {
                in_record = true;
            }
            continue;
        }
        if !in_record {
            continue;
        }
        if title.is_none() {
            title = extract_parenthesized_value(trimmed, "android.title=");
        }
        if text.is_none() {
            text = extract_parenthesized_value(trimmed, "android.text=");
        }
        if big_text.is_none() {
            big_text = extract_parenthesized_value(trimmed, "android.bigText=");
        }
        if trimmed.starts_with("mSensitiveContent=") {
            break;
        }
    }

    let final_title = title.unwrap_or_default();
    let final_text = big_text.or(text).unwrap_or_default();
    if final_title.is_empty() && final_text.is_empty() {
        None
    } else {
        Some((final_title, final_text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
    NotificationRecord(0x0e835f48: pkg=com.google.android.gm user=UserHandle{0} id=-166 tag=t importance=3 key=0|com.google.android.gm|-166|t|10492: Notification(channel=c vis=PRIVATE publicVersion=Notification(channel=c vis=PUBLIC)))
                android.title=String (SBICARD)
                android.text=SpannableString (Your OTP is 749201 for transaction)
                android.title=String (1 new message)
                android.text=null
      mSensitiveContent=true
    NotificationRecord(0x01: pkg=com.whatsapp user=UserHandle{0} id=1 tag=null importance=4 key=0|com.whatsapp|1|null|1000: Notification(channel=c))
                android.title=String (Alice)
                android.text=String (Summary)
                android.bigText=SpannableString (Full 6-digit login code is 582910)
    "#;

    #[test]
    fn parse_unredacted_notification_extracts_outer_title_and_text_ignoring_public_version() {
        let res = parse_unredacted_notification(SAMPLE, "0|com.google.android.gm|-166|t|10492");
        assert_eq!(
            res,
            Some(("SBICARD".into(), "Your OTP is 749201 for transaction".into()))
        );
    }

    #[test]
    fn parse_unredacted_notification_prefers_big_text_and_handles_missing_key() {
        let res = parse_unredacted_notification(SAMPLE, "0|com.whatsapp|1|null|1000");
        assert_eq!(
            res,
            Some(("Alice".into(), "Full 6-digit login code is 582910".into()))
        );
        assert_eq!(parse_unredacted_notification(SAMPLE, "missing|key"), None);
    }
}
