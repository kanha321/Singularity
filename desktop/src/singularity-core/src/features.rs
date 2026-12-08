pub mod audio;
pub mod biometric;
pub mod browser;
pub mod calling;
pub mod camera;
pub mod clipboard;
pub mod find;
pub mod input;
pub mod media;
pub mod monitor;
pub mod notification;
pub mod otp;
pub mod session_power;
pub mod storage;
pub mod terminal;

pub use self::audio::AudioFeature;
pub use self::biometric::BiometricFeature;
pub use self::browser::BrowserFeature;
pub use self::calling::CallingFeature;
pub use self::camera::CameraFeature;
pub use self::clipboard::ClipboardFeature;
pub use self::find::FindFeature;
pub use self::input::InputFeature;
pub use self::media::MediaFeature;
pub use self::monitor::MonitorFeature;
pub use self::notification::NotificationFeature;
pub use self::otp::OtpAutoCopyFeature;
pub use self::session_power::SessionPowerFeature;
pub use self::storage::StorageFeature;
pub use self::terminal::TerminalFeature;

use crate::feature::FeatureRegistry;

/// Registers all built-in pluggable features so new features require only one line here.
pub fn builtin_registry() -> FeatureRegistry {
    let mut reg = FeatureRegistry::new();
    reg.register(Box::new(ClipboardFeature::default()));
    reg.register(Box::new(CallingFeature::default()));
    reg.register(Box::new(StorageFeature::default()));
    reg.register(Box::new(BiometricFeature::default()));
    reg.register(Box::new(CameraFeature::default()));
    reg.register(Box::new(BrowserFeature::default()));
    reg.register(Box::new(FindFeature::default()));
    reg.register(Box::new(AudioFeature::default()));
    reg.register(Box::new(NotificationFeature::default()));
    reg.register(Box::new(MediaFeature::default()));
    reg.register(Box::new(SessionPowerFeature::default()));
    reg.register(Box::new(OtpAutoCopyFeature::default()));
    reg.register(Box::new(MonitorFeature::default()));
    reg.register(Box::new(TerminalFeature::default()));
    reg.register(Box::new(InputFeature::default()));
    reg
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature::DisconnectTier;

    #[test]
    fn builtin_registry_includes_all_pluggable_features() {
        let reg = builtin_registry();
        assert_eq!(reg.statuses().len(), 15);
    }

    #[test]
    fn all_builtin_features_have_expected_lifecycle_tiers() {
        let reg = builtin_registry();
        for id in ["input", "camera", "audio", "session_power"] {
            assert_eq!(reg.tier_of(id), Some(DisconnectTier::Urgent), "{id}");
        }
        for id in [
            "clipboard", "calling", "biometric", "browser", "find",
            "notification", "media", "otp", "monitor", "terminal",
        ] {
            assert_eq!(reg.tier_of(id), Some(DisconnectTier::Normal), "{id}");
        }
        assert_eq!(reg.tier_of("storage"), Some(DisconnectTier::DeferredTeardown));
    }
}
