use async_trait::async_trait;
use singularity_protocol::PhoneNotification;
use crate::error::Result;

/// Host OS clipboard integration port (e.g., Wayland wl-clipboard).
#[async_trait]
pub trait HostClipboardPort: Send + Sync {
    async fn set_clipboard(&self, _text: &str) -> Result<()> { Ok(()) }
    async fn broadcast_local_clip(&self, _text: &str) -> Result<()> { Ok(()) }
    async fn on_session_disconnected(&self) -> Result<()> { Ok(()) }
}

/// Host desktop lockscreen & power lifecycle port (e.g., Hyprlock/DMS/logind/systemd).
#[async_trait]
pub trait HostLockerPort: Send + Sync {
    async fn is_locked(&self) -> bool { false }
    async fn is_logged_in(&self) -> bool { true }
    async fn set_keep_awake(&self, _enabled: bool) -> Result<()> { Ok(()) }
    async fn lock(&self) -> Result<()> { Ok(()) }
    async fn unlock(&self) -> Result<()> { Ok(()) }
    async fn logout(&self) -> Result<()> { Ok(()) }
    async fn reboot(&self) -> Result<()> { Ok(()) }
    async fn shutdown(&self) -> Result<()> { Ok(()) }
    async fn suspend(&self) -> Result<()> { Ok(()) }
    async fn hibernate(&self) -> Result<()> { Ok(()) }
}

/// Host desktop URL launcher port (e.g., xdg-open).
#[async_trait]
pub trait HostLauncherPort: Send + Sync {
    async fn open_url(&self, _url: &str) -> Result<()> { Ok(()) }
}

/// Host desktop notification port (e.g., D-Bus org.freedesktop.Notifications).
#[async_trait]
pub trait HostNotifierPort: Send + Sync {
    async fn post_phone_notification(&self, _notif: PhoneNotification, _is_locked: bool) -> Result<()> { Ok(()) }
    async fn dismiss_phone_notification(&self, _phone_id: &str) -> Result<()> { Ok(()) }
    async fn notify_alert(&self, _title: &str, _body: &str, _critical: bool) -> Result<()> { Ok(()) }
    async fn send_reply(&self, _id: &str, _text: &str) -> Result<()> { Ok(()) }
    async fn invoke_action(&self, _id: &str, _action_id: &str) -> Result<()> { Ok(()) }
    async fn active_notifications(&self) -> Vec<PhoneNotification> { Vec::new() }
    async fn clear_session_notifications(&self) -> Result<()> { Ok(()) }
}

/// Default no-op host adapter for offline unit tests and disabled subsystems.
#[derive(Debug, Default)]
pub struct NoopDesktopPorts;

impl HostClipboardPort for NoopDesktopPorts {}
impl HostLockerPort for NoopDesktopPorts {}
impl HostLauncherPort for NoopDesktopPorts {}
impl HostNotifierPort for NoopDesktopPorts {}
