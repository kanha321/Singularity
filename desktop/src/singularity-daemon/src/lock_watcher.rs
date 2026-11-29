pub mod action_handler;
pub mod adapter;
pub mod adapters;
pub mod audio_action;
pub mod clipboard_sync;
pub mod detector;
pub mod input_activity;
pub mod media_sync;
pub mod proximity;
pub mod session;
pub mod socket2;
pub mod stream;

pub use action_handler::{handle_lock_actions, handle_phone_notifications};
#[allow(unused_imports)]
pub use adapter::LockerAdapter;
pub use detector::resolve_adapter;
pub use input_activity::InputActivityTracker;
pub use media_sync::MediaSynchronizer;
pub use proximity::ProximityLockManager;
pub use stream::*;

use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{watch, Notify, RwLock};
use singularity_core::{FeatureRegistry, HostBridge};
use singularity_protocol::constants::{DEFAULT_FILE_SERVER_PORT, SINGULARITY_APP_SOCKET};
use crate::auth_cache::SharedAuthCache;
use crate::clipboard::ClipboardSyncState;
use crate::transport::SharedDeviceBridge;

#[allow(clippy::too_many_arguments)]
pub fn start_lock_watcher(
    active_device: Arc<RwLock<String>>,
    auth_cache: SharedAuthCache,
    locker: Arc<dyn LockerAdapter>,
    registry: Arc<FeatureRegistry>,
    device_bridge: SharedDeviceBridge,
    host_bridge: Arc<HostBridge>,
    clip_sync: Arc<ClipboardSyncState>,
    dead_link_tx: watch::Sender<u64>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let notify = Arc::new(Notify::new());
        let _socket2 = socket2::start_socket2_listener(Arc::clone(&notify));
        let mut proximity = ProximityLockManager::new(InputActivityTracker::start());
        let notif_hub = crate::notification::NotificationHub::global().await;

        let mut client: Option<AppBridgeStream> = None;
        let mut last_addr = String::new();
        let mut cached_sinks = Vec::new();
        let mut last_sink_refresh = std::time::Instant::now() - Duration::from_secs(10);
        let mut cached_route = None;
        let mut last_route_refresh = std::time::Instant::now() - Duration::from_secs(10);
        let mut last_phone_media = None;
        let mut last_comp_ping = std::time::Instant::now();
        let mut pending_refresh_clip: Option<String> = None;

        loop {
            let adb_address = active_device.read().await.clone();
            if adb_address == "auto" {
                client = None;
                let _ = host_bridge.audio().stop_stream().await;
                proximity.on_disconnected(&*locker).await;
                tokio::time::sleep(Duration::from_millis(500)).await;
                continue;
            }
            if adb_address != last_addr {
                last_addr = adb_address.clone();
                client = None;
                let _ = host_bridge.audio().stop_stream().await;
            }

            let cur_locked = host_bridge.locker().is_locked().await;
            let cur_logged_in = host_bridge.locker().is_logged_in().await;
            let dev_guard = device_bridge.read().await.clone();
            if client.is_none() { client = AppBridgeStream::connect(&adb_address, dev_guard.as_deref()).await.ok(); }

            if last_sink_refresh.elapsed() >= Duration::from_millis(2000) || cached_sinks.is_empty() {
                cached_sinks = host_bridge.audio().query_sinks().await;
                last_sink_refresh = std::time::Instant::now();
            }
            if last_route_refresh.elapsed() >= Duration::from_millis(500) || cached_route.is_none() {
                cached_route = host_bridge.audio().active_route(last_phone_media.as_ref()).await;
                last_route_refresh = std::time::Instant::now();
            }

            let cam_status = host_bridge.camera().status().await;
            let media = host_bridge.media().active_media_state(DEFAULT_FILE_SERVER_PORT).await;
            let phone_action = host_bridge.media().pop_phone_action().await;
            let mut fast_loop = phone_action.is_some();
            let mut phone_playing = false;

            let (d_notifs, d_dism, d_actions) = notif_hub.pop_events_for_phone().await;
            let ring_cmd = if client.is_some() { crate::find::pop_ring_request() } else { None };
            if let Some(ref mut stream) = client {
                match stream.exchange(
                    cur_locked, cur_logged_in, &auth_cache, &cam_status, media.as_ref(),
                    phone_action.as_ref(), Some(&cached_sinks), cached_route.as_ref(),
                    Some(&d_notifs), Some(&d_dism), Some(&d_actions), ring_cmd, pending_refresh_clip.as_deref(),
                ).await {
                    Ok(actions) => {
                        if let Some(ringing) = actions.phone_ringing {
                            let was_ringing = crate::find::is_ringing();
                            crate::find::update_ringing_state(ringing);
                            if was_ringing && !ringing {
                                let _ = host_bridge.notifier().notify_alert("✅ Device Located", "Phone siren was silenced from the phone.", false).await;
                            }
                        }
                        handle_phone_notifications(&actions.phone_notifications, cur_locked, &registry, &device_bridge, &host_bridge).await;
                        for p_d in &actions.phone_dismissals { let _ = host_bridge.notifier().dismiss_phone_notification(&p_d.id).await; }
                        proximity.on_connected(&*locker).await;
                        phone_playing = actions.phone_media.as_ref().map(|m| m.status.eq_ignore_ascii_case("playing")).unwrap_or(false);
                        last_phone_media = actions.phone_media.clone();
                        let _ = host_bridge.media().update_phone_media(actions.phone_media.clone()).await;
                        handle_lock_actions(&actions, &auth_cache, &registry, &device_bridge, &host_bridge).await;
                        pending_refresh_clip = clipboard_sync::sync_lock_clipboard_state(&actions, &clip_sync);
                        fast_loop = fast_loop || pending_refresh_clip.is_some() || actions.camera.is_some() || actions.media_action.is_some() || actions.audio_command.is_some() || actions.lock || actions.unlock;
                        if last_comp_ping.elapsed() >= Duration::from_secs(5) {
                            last_comp_ping = std::time::Instant::now();
                            let comp_dev = adb_address.clone();
                            tokio::spawn(async move { crate::companion::ping(&comp_dev).await; });
                        }
                    }
                    Err(e) => {
                        if let Some(c) = ring_cmd { crate::find::set_ring_request(c); }
                        tracing::debug!(target: "lock_watcher", "AppBridge socket dropped: {}, will reconnect", e);
                        client = None;
                        let comp_dev = adb_address.clone();
                        tokio::spawn(async move { crate::companion::kill_audio(&comp_dev).await; });
                        let _ = host_bridge.audio().stop_stream().await;
                        if let Some(ref dev) = dev_guard { let _ = dev.shell().cleanup_audio_server().await; }
                        crate::transport::AdbTunnel::cleanup_unix(&adb_address, SINGULARITY_APP_SOCKET).await;
                        clipboard_sync::notify_if_adb_unreachable(&adb_address, &dead_link_tx).await;
                        proximity.on_disconnected(&*locker).await;
                    }
                }
            } else {
                let _ = host_bridge.audio().stop_stream().await;
                proximity.on_disconnected(&*locker).await;
            }

            proximity.check_inactivity_lock(&*locker, cur_locked).await;
            let is_media_playing = media.as_ref().map(|m| m.status.eq_ignore_ascii_case("playing")).unwrap_or(false) || phone_playing;
            let sleep_dur = if fast_loop { Duration::from_millis(50) } else if is_media_playing { Duration::from_millis(200) } else { Duration::from_millis(300) };
            tokio::select! { _ = notify.notified() => {}, _ = tokio::time::sleep(sleep_dur) => {} }
        }
    })
}
