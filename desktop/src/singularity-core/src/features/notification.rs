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

pub struct NotificationFeature {
    connected: bool,
}

impl NotificationFeature {
    pub fn new() -> Self { Self { connected: false } }
}

impl Default for NotificationFeature {
    fn default() -> Self { Self::new() }
}

#[async_trait]
impl Feature for NotificationFeature {
    fn id(&self) -> &'static str { "notification" }
    fn name(&self) -> &'static str { "Notification Sync" }

    fn requirements(&self) -> FeatureRequirements {
        FeatureRequirements {
            root: RequirementLevel::Optional,
            shell: RequirementLevel::Optional,
            app: RequirementLevel::Required,
        }
    }

    fn status(&self) -> FeatureStatus {
        let state = if self.connected { FeatureState::Active } else { FeatureState::Inactive };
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

    async fn on_disconnected(&mut self, host: &HostBridge) -> Result<()> {
        self.connected = false;
        let _ = host.notifier().clear_session_notifications().await;
        Ok(())
    }

    async fn on_event(&mut self, _event: &DeviceEvent, _ctx: &FeatureContext<'_>) -> Result<()> { Ok(()) }

    async fn on_command(&mut self, cmd: &FeatureCommand, ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
        match cmd.action.as_str() {
            "reply" => {
                let id = cmd.payload.get("id").and_then(|v| v.as_str()).unwrap_or("");
                let text = cmd.payload.get("text").and_then(|v| v.as_str()).unwrap_or("");
                ctx.host.notifier().send_reply(id, text).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "sent": true })))
            }
            "action" => {
                let id = cmd.payload.get("id").and_then(|v| v.as_str()).unwrap_or("");
                let action_id = cmd.payload.get("action_id").and_then(|v| v.as_str()).unwrap_or("");
                ctx.host.notifier().invoke_action(id, action_id).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "invoked": true })))
            }
            "list" => {
                let items: Vec<PhoneNotification> = ctx.host.notifier().active_notifications().await;
                Ok(CommandResponse::Ok(serde_json::to_value(items)?))
            }
            "post" => {
                let mut notif: PhoneNotification = serde_json::from_value(cmd.payload.get("notification").cloned().unwrap_or_default())?;
                let locked = cmd.payload.get("locked").and_then(|v| v.as_bool()).unwrap_or(false);
                if notif.is_redacted {
                    if let Some(dev) = ctx.device {
                        if let Ok(Some((t, b))) = dev.shell().read_unredacted_notification(&notif.id).await {
                            if !t.is_empty() { notif.title = t; }
                            if !b.is_empty() { notif.text = b; notif.is_redacted = false; notif.is_sensitive = true; }
                        }
                    }
                }
                ctx.host.notifier().post_phone_notification(notif.clone(), locked).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "posted": true, "notification": notif })))
            }
            "dismiss" => {
                let id = cmd.payload.get("id").and_then(|v| v.as_str()).unwrap_or("");
                ctx.host.notifier().dismiss_phone_notification(id).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "dismissed": true })))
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

    struct FakeNotifier { replies: Mutex<Vec<(String, String)>> }

    #[async_trait]
    impl HostNotifierPort for FakeNotifier {
        async fn send_reply(&self, id: &str, text: &str) -> Result<()> {
            self.replies.lock().await.push((id.into(), text.into()));
            Ok(())
        }
    }

    #[tokio::test]
    async fn notification_feature_dispatches_reply_through_host_port() {
        let mut feature = NotificationFeature::default();
        let port = Arc::new(FakeNotifier { replies: Mutex::new(Vec::new()) });
        let host = HostBridge::noop().with_notifier(port.clone());
        let ctx = FeatureContext::new(None, &host);

        feature.on_command(&FeatureCommand {
            target_feature: "notification".into(),
            action: "reply".into(),
            payload: serde_json::json!({ "id": "n1", "text": "omw" }),
        }, &ctx).await.unwrap();
        assert_eq!(port.replies.lock().await.as_slice(), &[("n1".into(), "omw".into())]);
    }

    struct RecordingNotifier(Mutex<Vec<PhoneNotification>>);
    #[async_trait]
    impl HostNotifierPort for RecordingNotifier {
        async fn post_phone_notification(&self, notif: PhoneNotification, _is_locked: bool) -> Result<()> {
            self.0.lock().await.push(notif);
            Ok(())
        }
    }

    struct DumpShell;
    #[async_trait]
    impl crate::bridge::ShellCommandRunner for DumpShell {
        async fn exec_command(&self, _command: &str) -> Result<String> {
            Ok("NotificationRecord(0x1: pkg=sms key=0|sms|1|null|1000: Notification())\nandroid.title=String (HDFC)\nandroid.text=String (Use OTP 749201)\n".into())
        }
    }

    #[tokio::test]
    async fn notification_post_unredacts_redacted_notification_via_shell_bridge() {
        let mut feature = NotificationFeature::default();
        let port = Arc::new(RecordingNotifier(Mutex::new(Vec::new())));
        let host = HostBridge::noop().with_notifier(port.clone());
        let shell = Arc::new(crate::bridge::ShellBridge::with_runner(Arc::new(DumpShell)));
        let dev = crate::bridge::DeviceBridge::unrooted(
            crate::bridge::DeviceInfo { serial: "s".into(), model: "m".into(), android_version: "16".into() },
            shell, None,
        );
        let ctx = FeatureContext::new(Some(&dev), &host);
        let redacted = PhoneNotification {
            id: "0|sms|1|null|1000".into(),
            title: "HDFC".into(),
            text: "Sensitive notification content hidden".into(),
            is_sensitive: true,
            is_redacted: true,
            ..Default::default()
        };
        let res = feature.on_command(&FeatureCommand {
            target_feature: "notification".into(),
            action: "post".into(),
            payload: serde_json::json!({ "notification": redacted, "locked": false }),
        }, &ctx).await.unwrap();
        let posted = port.0.lock().await;
        assert_eq!(posted[0].text, "Use OTP 749201");
        assert!(!posted[0].is_redacted);
        assert!(matches!(res, CommandResponse::Ok(v) if v.get("notification").and_then(|n| n.get("text")).and_then(|t| t.as_str()) == Some("Use OTP 749201")));
    }
}
