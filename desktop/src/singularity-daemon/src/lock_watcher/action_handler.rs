use std::sync::Arc;
use singularity_core::{CommandResponse, FeatureCommand, FeatureContext, FeatureRegistry, HostBridge};
use singularity_protocol::CameraLens;
use crate::auth_cache::SharedAuthCache;
use crate::lock_watcher::stream::LockActions;
use crate::transport::SharedDeviceBridge;

async fn dispatch(
    feature: &str,
    action: &str,
    payload: serde_json::Value,
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
) {
    let dev_guard = device_bridge.read().await.clone();
    let ctx = FeatureContext::new(dev_guard.as_deref(), host_bridge);
    let cmd = FeatureCommand { target_feature: feature.into(), action: action.into(), payload };
    if let Ok(CommandResponse::Err(e)) | Err(e) = registry.dispatch_command(&cmd, &ctx).await.map_err(|e| e.to_string()).and_then(|r| match r {
        CommandResponse::Err(e) => Err(e),
        other => Ok(other),
    }) {
        if feature == "camera" && action == "start" {
            let _ = host_bridge.notifier().notify_alert("📷 Camera Error", &e, true).await;
        } else {
            tracing::warn!(target: "lock_watcher", feature, action, error = %e, "Lock action dispatch failed");
        }
    }
}

pub async fn handle_lock_actions(
    actions: &LockActions,
    auth_cache: &SharedAuthCache,
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
) {
    if let Some(url) = &actions.open_url {
        dispatch("browser", "open_host_url", serde_json::json!({ "url": url }), registry, device_bridge, host_bridge).await;
    }
    if actions.lock {
        dispatch("session_power", "lock", serde_json::Value::Null, registry, device_bridge, host_bridge).await;
    }
    if actions.logout {
        dispatch("session_power", "logout", serde_json::Value::Null, registry, device_bridge, host_bridge).await;
    }
    if let Some(ref power) = actions.power {
        dispatch("session_power", power, serde_json::Value::Null, registry, device_bridge, host_bridge).await;
    }
    if actions.unlock {
        let cache = auth_cache.read().await;
        let denied = cache.is_denied("unlock") || cache.is_snoozed();
        drop(cache);
        if !denied {
            dispatch("session_power", "unlock", serde_json::Value::Null, registry, device_bridge, host_bridge).await;
        }
    }
    if let Some(ref cam_req) = actions.camera {
        handle_camera_action(cam_req, actions.camera_lens.as_deref(), registry, device_bridge, host_bridge).await;
    }
    if let Some(ref media_action) = actions.media_action {
        dispatch("media", "execute_action", serde_json::to_value(media_action).unwrap_or_default(), registry, device_bridge, host_bridge).await;
    }
    if let Some(ref audio_cmd) = actions.audio_command {
        dispatch("audio", "route_command", serde_json::to_value(audio_cmd).unwrap_or_default(), registry, device_bridge, host_bridge).await;
    }
}

async fn handle_camera_action(
    req: &str,
    lens_str: Option<&str>,
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
) {
    let lens = lens_str.and_then(parse_lens).unwrap_or(CameraLens::Main);
    match req {
        "start" => {
            let cfg = singularity_protocol::CameraConfig { lens, ..Default::default() };
            dispatch("camera", "start", serde_json::json!({ "config": cfg }), registry, device_bridge, host_bridge).await;
        }
        "stop" => dispatch("camera", "stop", serde_json::Value::Null, registry, device_bridge, host_bridge).await,
        "switch_lens" => {
            if let Some(l) = lens_str.and_then(parse_lens) {
                dispatch("camera", "lens", serde_json::json!({ "lens": l }), registry, device_bridge, host_bridge).await;
            }
        }
        other => tracing::warn!(target: "lock_watcher", "Unknown camera request: {other}"),
    }
}

fn parse_lens(s: &str) -> Option<CameraLens> {
    match s {
        "main" => Some(CameraLens::Main),
        "ultrawide" => Some(CameraLens::Ultrawide),
        "front" => Some(CameraLens::Front),
        _ => None,
    }
}

pub async fn handle_phone_notifications(
    notifications: &[singularity_protocol::PhoneNotification],
    is_locked: bool,
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
) {
    if notifications.is_empty() {
        return;
    }
    let dev_guard = device_bridge.read().await.clone();
    let ctx = FeatureContext::new(dev_guard.as_deref(), host_bridge);
    for p_n in notifications {
        let post_cmd = FeatureCommand {
            target_feature: "notification".into(),
            action: "post".into(),
            payload: serde_json::json!({ "notification": p_n, "locked": is_locked }),
        };
        let resolved = match registry.dispatch_command(&post_cmd, &ctx).await {
            Ok(CommandResponse::Ok(val)) => val
                .get("notification")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_else(|| p_n.clone()),
            _ => p_n.clone(),
        };
        let otp_cmd = FeatureCommand {
            target_feature: "otp".into(),
            action: "process_notification".into(),
            payload: serde_json::json!({ "notification": resolved, "locked": is_locked }),
        };
        if let Ok(CommandResponse::Ok(val)) = registry.dispatch_command(&otp_cmd, &ctx).await {
            if let Some(code) = val.get("otp").and_then(|v| v.as_str()) {
                let sender = val.get("sender").and_then(|v| v.as_str()).unwrap_or("");
                let ev = singularity_core::DeviceEvent::OtpReceived {
                    code: code.to_string(),
                    sender: sender.to_string(),
                };
                registry.dispatch_event(&ev, &ctx).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use tokio::sync::Mutex;
    use singularity_core::bridge::{DeviceBridge, DeviceInfo, ShellBridge, ShellCommandRunner};
    use singularity_core::host::{HostClipboardPort, HostNotifierPort};
    use singularity_protocol::PhoneNotification;

    struct DumpShell;
    #[async_trait]
    impl ShellCommandRunner for DumpShell {
        async fn exec_command(&self, _command: &str) -> singularity_core::error::Result<String> {
            Ok("NotificationRecord(0x1: pkg=sms key=0|sms|9|null|1000: Notification())\nandroid.title=String (Bank)\nandroid.text=String (Use OTP 749201)\n".into())
        }
    }

    struct CaptureHost {
        clips: Mutex<Vec<String>>,
        notifs: Mutex<Vec<PhoneNotification>>,
    }
    #[async_trait]
    impl HostClipboardPort for CaptureHost {
        async fn set_clipboard(&self, text: &str) -> singularity_core::error::Result<()> {
            self.clips.lock().await.push(text.into());
            Ok(())
        }
    }
    #[async_trait]
    impl HostNotifierPort for CaptureHost {
        async fn post_phone_notification(&self, notif: PhoneNotification, _is_locked: bool) -> singularity_core::error::Result<()> {
            self.notifs.lock().await.push(notif);
            Ok(())
        }
    }

    #[tokio::test]
    async fn handle_phone_notifications_unredacts_posts_and_copies_otp() {
        let reg = Arc::new(singularity_core::builtin_registry());
        let slot = crate::transport::new_shared_device_bridge();
        let dev = DeviceBridge::unrooted(
            DeviceInfo { serial: "s".into(), model: "m".into(), android_version: "16".into() },
            Arc::new(ShellBridge::with_runner(Arc::new(DumpShell))),
            None,
        );
        *slot.write().await = Some(Arc::new(dev));
        let cap = Arc::new(CaptureHost { clips: Mutex::new(Vec::new()), notifs: Mutex::new(Vec::new()) });
        let host = Arc::new(HostBridge::noop().with_clipboard(cap.clone()).with_notifier(cap.clone()));
        let raw = PhoneNotification {
            id: "0|sms|9|null|1000".into(),
            app_name: "Messages".into(),
            title: "Bank".into(),
            text: "Sensitive notification content hidden".into(),
            is_sensitive: true,
            is_redacted: true,
            ..Default::default()
        };
        handle_phone_notifications(&[raw], false, &reg, &slot, &host).await;
        assert_eq!(cap.notifs.lock().await.len(), 1);
        assert_eq!(cap.notifs.lock().await[0].text, "Use OTP 749201");
        assert_eq!(cap.clips.lock().await.as_slice(), &["749201"]);
    }
}
