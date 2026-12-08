use async_trait::async_trait;
use std::sync::Arc;
use singularity_core::error::{CoreError, Result};
use singularity_core::host::{HostClipboardPort, HostLauncherPort, HostLockerPort, HostNotifierPort};
use singularity_protocol::PhoneNotification;
use crate::clipboard::ClipboardSyncState;
use crate::display::DisplayBackend;
use crate::lock_watcher::adapter::ShellAdapter;
use crate::lock_watcher::session;
use crate::notification::NotificationHub;

pub struct DaemonClipboardAdapter {
    pub clip_sync: Arc<ClipboardSyncState>,
    pub display: Arc<dyn DisplayBackend>,
}

#[async_trait]
impl HostClipboardPort for DaemonClipboardAdapter {
    async fn set_clipboard(&self, text: &str) -> Result<()> {
        let payload = text.to_string();
        let display = Arc::clone(&self.display);
        tokio::task::spawn_blocking(move || display.write_clipboard(&payload))
            .await
            .map_err(|e| CoreError::FeatureError { feature: "clipboard", message: e.to_string() })?
            .map_err(|e| CoreError::FeatureError { feature: "clipboard", message: e.to_string() })?;
        Ok(())
    }

    async fn broadcast_local_clip(&self, text: &str) -> Result<()> {
        self.clip_sync.submit_local(text);
        Ok(())
    }

    async fn on_session_disconnected(&self) -> Result<()> {
        self.clip_sync.reset_session();
        Ok(())
    }
}

pub struct DaemonLockerAdapter {
    pub adapter: Arc<dyn ShellAdapter>,
}

#[async_trait]
impl HostLockerPort for DaemonLockerAdapter {
    async fn is_locked(&self) -> bool { session::query_pc_screen_locked(&*self.adapter).await }
    async fn is_logged_in(&self) -> bool { session::query_pc_logged_in().await }
    async fn set_keep_awake(&self, enabled: bool) -> Result<()> {
        if enabled {
            let _ = self.adapter.inhibit_idle().await;
        } else {
            let _ = self.adapter.uninhibit_idle().await;
        }
        Ok(())
    }
    async fn lock(&self) -> Result<()> { session::trigger_pc_lock(&*self.adapter).await; Ok(()) }
    async fn unlock(&self) -> Result<()> { session::trigger_pc_unlock(&*self.adapter).await; Ok(()) }
    async fn logout(&self) -> Result<()> { session::trigger_pc_logout().await; Ok(()) }
    async fn reboot(&self) -> Result<()> { session::trigger_pc_reboot().await; Ok(()) }
    async fn shutdown(&self) -> Result<()> { session::trigger_pc_shutdown().await; Ok(()) }
    async fn suspend(&self) -> Result<()> { session::trigger_pc_suspend(&*self.adapter).await; Ok(()) }
    async fn hibernate(&self) -> Result<()> { session::trigger_pc_hibernate(&*self.adapter).await; Ok(()) }
}

pub struct DaemonLauncherAdapter;

#[async_trait]
impl HostLauncherPort for DaemonLauncherAdapter {
    async fn open_url(&self, url: &str) -> Result<()> {
        let u = url.to_string();
        tokio::spawn(async move {
            let _ = tokio::process::Command::new("xdg-open").arg(&u).status().await;
        });
        Ok(())
    }
}

pub struct DaemonNotifierAdapter;

#[async_trait]
impl HostNotifierPort for DaemonNotifierAdapter {
    async fn post_phone_notification(&self, notif: PhoneNotification, is_locked: bool) -> Result<()> {
        NotificationHub::global().await.post_phone_notification(notif, is_locked).await;
        Ok(())
    }

    async fn dismiss_phone_notification(&self, phone_id: &str) -> Result<()> {
        NotificationHub::global().await.dismiss_from_phone(phone_id).await;
        Ok(())
    }

    async fn notify_alert(&self, title: &str, body: &str, critical: bool) -> Result<()> {
        let (t, b) = (title.to_string(), body.to_string());
        tokio::spawn(async move {
            crate::notification::dbus_sender::send_desktop_alert(&t, &b, critical).await;
        });
        Ok(())
    }

    async fn send_reply(&self, id: &str, text: &str) -> Result<()> {
        NotificationHub::global().await.send_reply(id, text).await;
        Ok(())
    }

    async fn invoke_action(&self, id: &str, action_id: &str) -> Result<()> {
        NotificationHub::global().await.invoke_action(id, action_id).await;
        Ok(())
    }

    async fn active_notifications(&self) -> Vec<PhoneNotification> {
        NotificationHub::global().await.get_active_notifications().await
    }

    async fn clear_session_notifications(&self) -> Result<()> {
        NotificationHub::global().await.clear_session().await;
        Ok(())
    }
}
