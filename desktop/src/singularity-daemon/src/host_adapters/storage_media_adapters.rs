use async_trait::async_trait;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;
use singularity_core::bridge::RootBridge;
use singularity_core::error::{CoreError, Result};
use singularity_core::host::{HostMediaPort, HostStoragePort};
use singularity_protocol::{MediaAction, MediaState};
use crate::constants::{DEFAULT_PHONE_MOUNT_PATH, DEFAULT_ROOT_MOUNT_PATH, DEFAULT_ROOT_STORAGE_PORT};
use crate::lock_watcher::media_sync::MediaSynchronizer;
use crate::storage;
use crate::transport::{AdbTunnel, SharedDeviceBridge};

pub struct DaemonStorageAdapter {
    pub device_bridge: SharedDeviceBridge,
    pub active_mounts: Arc<Mutex<Vec<PathBuf>>>,
    pub storage_tunnel: Arc<Mutex<Option<AdbTunnel>>>,
    pub auto_mount_enabled: bool,
}

impl DaemonStorageAdapter {
    async fn resolve_root(&self, serial: &str) -> Option<Arc<RootBridge>> {
        let guard = self.device_bridge.read().await;
        guard.as_ref().filter(|d| d.info.serial == serial).and_then(|d| d.root().ok().cloned())
    }

    async fn track_mount(&self, mount_point: PathBuf) {
        let mut guard = self.active_mounts.lock().await;
        if !guard.contains(&mount_point) {
            guard.push(mount_point);
        }
    }
}

#[async_trait]
impl HostStoragePort for DaemonStorageAdapter {
    async fn mount(&self, serial: &str, remote_path: Option<String>, has_root: bool) -> Result<String> {
        let root_bridge = self.resolve_root(serial).await;
        if let Some(target_remote) = remote_path {
            storage::ensure_device_storage_ready(serial).await
                .map_err(|e| CoreError::FeatureError { feature: "storage", message: e.to_string() })?;
            if target_remote == "/" {
                let root = root_bridge.as_deref().ok_or(CoreError::BridgeUnavailable("RootBridge"))?;
                let phone_mount = PathBuf::from(DEFAULT_PHONE_MOUNT_PATH);
                if !self.active_mounts.lock().await.contains(&phone_mount) {
                    storage::mount_phone(serial, "/sdcard", &phone_mount)
                        .map_err(|e| CoreError::FeatureError { feature: "storage", message: e.to_string() })?;
                    self.track_mount(phone_mount).await;
                }
                let root_mount = PathBuf::from(DEFAULT_ROOT_MOUNT_PATH);
                storage::mount_root_with(serial, &root_mount, root, &storage::MadbfsMounter).await
                    .map_err(|e| CoreError::FeatureError { feature: "storage", message: e.to_string() })?;
                self.track_mount(root_mount.clone()).await;
                return Ok(root_mount.to_string_lossy().to_string());
            }
            let mount_point = PathBuf::from(DEFAULT_PHONE_MOUNT_PATH);
            storage::mount_phone(serial, &target_remote, &mount_point)
                .map_err(|e| CoreError::FeatureError { feature: "storage", message: e.to_string() })?;
            self.track_mount(mount_point.clone()).await;
            return Ok(mount_point.to_string_lossy().to_string());
        }
        storage::mount_phone_storage(serial, has_root, root_bridge.as_deref(), Arc::clone(&self.active_mounts)).await
            .map_err(|e| CoreError::FeatureError { feature: "storage", message: e.to_string() })
    }

    async fn unmount(&self) -> Result<()> {
        let mounts = self.active_mounts.lock().await.drain(..).collect::<Vec<_>>();
        for mp in mounts { let _ = storage::unmount_phone(&mp); }
        if let Some(dev) = self.device_bridge.read().await.as_ref() {
            if let Ok(root) = dev.root() {
                let _ = root.stop_root_storage_server(DEFAULT_ROOT_STORAGE_PORT).await;
            }
        }
        *self.storage_tunnel.lock().await = None;
        Ok(())
    }

    async fn auto_mount(&self, serial: &str, has_root: bool) -> Result<bool> {
        let root_bridge = self.resolve_root(serial).await;
        storage::auto_mount_phone_storage(
            serial, has_root, root_bridge.as_deref(), self.auto_mount_enabled,
            Arc::clone(&self.active_mounts), Arc::clone(&self.storage_tunnel),
        ).await.map_err(|e| CoreError::FeatureError { feature: "storage", message: e.to_string() })
    }
}

pub struct DaemonMediaAdapter {
    pub media_sync: Arc<Mutex<MediaSynchronizer>>,
}

#[async_trait]
impl HostMediaPort for DaemonMediaAdapter {
    async fn active_media_state(&self, port: u16) -> Option<MediaState> {
        crate::media::mpris::get_active_media_state(None, port).await
    }
    async fn execute_media_action(&self, action: &MediaAction) -> Result<()> {
        crate::media::mpris::execute_media_action(action).await;
        Ok(())
    }
    async fn update_phone_media(&self, state: Option<MediaState>) -> Result<()> {
        let mut sync = self.media_sync.lock().await;
        sync.sync_states(None, state.as_ref()).await;
        Ok(())
    }
    async fn pop_phone_action(&self) -> Option<MediaAction> {
        self.media_sync.lock().await.pop_action()
    }
}
