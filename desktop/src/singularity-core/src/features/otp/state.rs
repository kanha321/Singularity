use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub struct OtpState {
    pub total_extracted: u64,
    pub last_otp: Option<String>,
    recent: HashMap<String, Instant>,
}

impl OtpState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn check_and_record(&mut self, notif_id: &str, code: &str, ttl: Duration) -> bool {
        let now = Instant::now();
        self.recent.retain(|_, seen| now.duration_since(*seen) < ttl);
        let key = format!("{notif_id}:{code}");
        if self.recent.contains_key(&key) || self.recent.contains_key(code) {
            return false;
        }
        self.recent.insert(key, now);
        self.recent.insert(code.to_string(), now);
        self.last_otp = Some(code.to_string());
        self.total_extracted += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_and_record_deduplicates_within_ttl() {
        let mut st = OtpState::new();
        assert!(st.check_and_record("n1", "582910", Duration::from_secs(60)));
        assert!(!st.check_and_record("n1", "582910", Duration::from_secs(60)));
        assert!(!st.check_and_record("n2", "582910", Duration::from_secs(60)));
        assert!(st.check_and_record("n2", "112233", Duration::from_secs(0)));
    }
}
