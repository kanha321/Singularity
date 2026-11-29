use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OtpConfig {
    pub enabled: bool,
    pub auto_copy: bool,
    pub copy_while_locked: bool,
    pub dedup_ttl_secs: u64,
}

impl Default for OtpConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_copy: true,
            copy_while_locked: false,
            dedup_ttl_secs: 60,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_otp_config_enables_auto_copy_and_guards_lockscreen() {
        let cfg = OtpConfig::default();
        assert!(cfg.enabled);
        assert!(cfg.auto_copy);
        assert!(!cfg.copy_while_locked);
        assert_eq!(cfg.dedup_ttl_secs, 60);
    }
}
