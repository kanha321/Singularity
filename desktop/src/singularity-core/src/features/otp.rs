pub mod config;
pub mod extractor;
pub mod state;

pub use self::config::OtpConfig;
pub use self::state::OtpState;

use async_trait::async_trait;
use singularity_protocol::PhoneNotification;
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::event::DeviceEvent;
use crate::feature::{
    CommandResponse, Feature, FeatureCommand, FeatureContext, FeatureRequirements, FeatureState,
    FeatureStatus, PauseReason, RequirementLevel,
};
use crate::host::HostBridge;

pub struct OtpAutoCopyFeature {
    config: OtpConfig,
    state: OtpState,
    connected: bool,
}

impl OtpAutoCopyFeature {
    pub fn new(config: OtpConfig) -> Self {
        Self { config, state: OtpState::new(), connected: false }
    }
}

impl Default for OtpAutoCopyFeature {
    fn default() -> Self { Self::new(OtpConfig::default()) }
}

#[async_trait]
impl Feature for OtpAutoCopyFeature {
    fn id(&self) -> &'static str { "otp" }
    fn name(&self) -> &'static str { "2FA / OTP Auto-Copy" }

    fn requirements(&self) -> FeatureRequirements {
        FeatureRequirements {
            root: RequirementLevel::Optional,
            shell: RequirementLevel::Optional,
            app: RequirementLevel::Required,
        }
    }

    fn status(&self) -> FeatureStatus {
        let state = if !self.config.enabled {
            FeatureState::Inactive
        } else if self.connected {
            FeatureState::Active
        } else {
            FeatureState::Inactive
        };
        FeatureStatus { id: self.id().into(), name: self.name().into(), state }
    }

    async fn on_connected(&mut self, device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        self.connected = device.has_app();
        Ok(())
    }

    async fn on_paused(&mut self, reason: PauseReason, _host: &HostBridge) -> Result<()> {
        if reason == PauseReason::TransientLinkLoss { self.connected = false; }
        Ok(())
    }

    async fn on_resumed(&mut self, device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        self.connected = device.has_app();
        Ok(())
    }

    async fn on_disconnected(&mut self, _host: &HostBridge) -> Result<()> {
        self.connected = false;
        self.state = OtpState::new();
        Ok(())
    }

    async fn on_event(&mut self, _event: &DeviceEvent, _ctx: &FeatureContext<'_>) -> Result<()> {
        Ok(())
    }

    async fn on_command(&mut self, cmd: &FeatureCommand, ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
        match cmd.action.as_str() {
            "status" => Ok(CommandResponse::Ok(serde_json::json!({
                "enabled": self.config.enabled,
                "auto_copy": self.config.auto_copy,
                "total_extracted": self.state.total_extracted,
                "last_otp": self.state.last_otp,
            }))),
            "set_enabled" => {
                self.config.enabled = cmd.payload.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
                Ok(CommandResponse::Ok(serde_json::json!({ "enabled": self.config.enabled })))
            }
            "process_notification" => {
                let notif: PhoneNotification = serde_json::from_value(cmd.payload.get("notification").cloned().unwrap_or_default())?;
                let locked = cmd.payload.get("locked").and_then(|v| v.as_bool()).unwrap_or(false);
                if !self.config.enabled || !self.config.auto_copy {
                    return Ok(CommandResponse::Ok(serde_json::json!({ "otp": serde_json::Value::Null })));
                }
                let Some(code) = extractor::extract_otp(&notif) else {
                    return Ok(CommandResponse::Ok(serde_json::json!({ "otp": serde_json::Value::Null })));
                };
                if locked && !self.config.copy_while_locked {
                    return Ok(CommandResponse::Ok(serde_json::json!({ "otp": serde_json::Value::Null, "masked": true })));
                }
                let ttl = std::time::Duration::from_secs(self.config.dedup_ttl_secs);
                if !self.state.check_and_record(&notif.id, &code, ttl) {
                    return Ok(CommandResponse::Ok(serde_json::json!({ "otp": serde_json::Value::Null, "duplicate": true })));
                }
                let sender = if notif.app_name.is_empty() { notif.title.clone() } else { notif.app_name.clone() };
                if let Some(dev) = ctx.device {
                    let _ = dev.broadcast(DeviceEvent::OtpReceived { code: code.clone(), sender: sender.clone() });
                }
                let _ = ctx.host.notifier().notify_alert(&format!("{sender} OTP: {code}"), "Copied 2FA code to clipboard.", false).await;
                Ok(CommandResponse::Ok(serde_json::json!({ "otp": code, "sender": sender })))
            }
            _ => Ok(CommandResponse::Unsupported),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::sync::Mutex;
    use crate::host::HostNotifierPort;

    struct RecordingNotifier(Mutex<Vec<(String, String)>>);

    #[async_trait]
    impl HostNotifierPort for RecordingNotifier {
        async fn notify_alert(&self, title: &str, body: &str, _urgent: bool) -> Result<()> {
            self.0.lock().await.push((title.into(), body.into()));
            Ok(())
        }
    }

    #[tokio::test]
    async fn otp_feature_extracts_code_when_unlocked_and_suppresses_when_locked() {
        let mut feature = OtpAutoCopyFeature::default();
        let notifier = Arc::new(RecordingNotifier(Mutex::new(Vec::new())));
        let host = HostBridge::noop().with_notifier(notifier.clone());
        let ctx = FeatureContext::new(None, &host);

        let notif = PhoneNotification {
            id: "k1".into(),
            app_name: "GitHub".into(),
            title: "GitHub".into(),
            text: "582910 is your verification code".into(),
            is_sensitive: true,
            ..Default::default()
        };

        let locked_res = feature.on_command(&FeatureCommand {
            target_feature: "otp".into(),
            action: "process_notification".into(),
            payload: serde_json::json!({ "notification": notif, "locked": true }),
        }, &ctx).await.unwrap();
        assert!(matches!(locked_res, CommandResponse::Ok(v) if v.get("masked").and_then(|m| m.as_bool()) == Some(true)));
        assert!(notifier.0.lock().await.is_empty());

        let unlocked_res = feature.on_command(&FeatureCommand {
            target_feature: "otp".into(),
            action: "process_notification".into(),
            payload: serde_json::json!({ "notification": notif, "locked": false }),
        }, &ctx).await.unwrap();
        assert!(matches!(unlocked_res, CommandResponse::Ok(v) if v.get("otp").and_then(|o| o.as_str()) == Some("582910")));
        assert_eq!(notifier.0.lock().await.len(), 1);
    }
}
