use serde::{Deserialize, Serialize};
use crate::audio::{ActiveAudioRouteInfo, AudioRouteCommand, AudioSinkInfo};
use crate::media::{MediaAction, MediaState};
use crate::notification::{
    DesktopNotification, NotificationActionInvoke, NotificationDismiss, PhoneNotification,
};

/// Biometric authentication challenge request routed to the Android companion app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppAuthRequest {
    pub reason: String,
    pub timeout_secs: u32,
}

/// Final outcome returned after biometric verification completes on the device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppAuthOutcome {
    pub success: bool,
    pub failed_attempts: u32,
    pub reason: Option<String>,
}

/// Public cryptographic identity returned by Android companion `"pair"` handshake.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevicePairingInfo {
    pub device_id: String,
    pub device_name: String,
    #[serde(default)]
    pub model: Option<String>,
    pub public_key: String,
}

/// Generic feature-scoped event emitted from the Android companion app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeatureAppEvent {
    pub feature: String,
    pub event: String,
    pub payload: serde_json::Value,
}

/// Typed outbound desktop state synchronized to the companion app per exchange cycle.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OutboundAppSync {
    pub locked: bool,
    pub logged_in: bool,
    pub camera_active: bool,
    pub camera_has_mic: bool,
    pub camera_lens: String,
    pub file_server_port: u16,
    pub file_server_host: Option<String>,
    pub media: Option<MediaState>,
    pub phone_media_action: Option<MediaAction>,
    pub audio_sinks: Vec<AudioSinkInfo>,
    pub active_audio_route: Option<ActiveAudioRouteInfo>,
    pub desktop_notifications: Vec<DesktopNotification>,
    pub desktop_dismissals: Vec<NotificationDismiss>,
    pub notification_action_invokes: Vec<NotificationActionInvoke>,
    pub ring_phone: Option<bool>,
}

/// Typed inbound actions and telemetry returned by the companion app.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct InboundAppSync {
    pub unlock: bool,
    pub lock: bool,
    pub logout: bool,
    pub power: Option<String>,
    pub open_url: Option<String>,
    pub camera: Option<String>,
    pub camera_lens: Option<String>,
    pub media_action: Option<MediaAction>,
    pub phone_media: Option<MediaState>,
    pub audio_command: Option<AudioRouteCommand>,
    pub phone_notifications: Vec<PhoneNotification>,
    pub phone_dismissals: Vec<NotificationDismiss>,
    pub phone_ringing: Option<bool>,
    pub feature_events: Vec<FeatureAppEvent>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_auth_request_and_outcome_roundtrip() {
        let req = AppAuthRequest { reason: "sudo".into(), timeout_secs: 15 };
        let json = serde_json::to_string(&req).unwrap();
        assert_eq!(serde_json::from_str::<AppAuthRequest>(&json).unwrap(), req);

        let out = AppAuthOutcome { success: true, failed_attempts: 0, reason: None };
        let o_json = serde_json::to_string(&out).unwrap();
        assert_eq!(serde_json::from_str::<AppAuthOutcome>(&o_json).unwrap(), out);
    }

    #[test]
    fn outbound_and_inbound_sync_default_roundtrip() {
        let out = OutboundAppSync { locked: true, file_server_port: 8920, ..Default::default() };
        let json = serde_json::to_string(&out).unwrap();
        assert_eq!(serde_json::from_str::<OutboundAppSync>(&json).unwrap(), out);

        let inbound = InboundAppSync { unlock: true, ..Default::default() };
        let in_json = serde_json::to_string(&inbound).unwrap();
        assert_eq!(serde_json::from_str::<InboundAppSync>(&in_json).unwrap(), inbound);
    }
}
