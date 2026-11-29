use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;
use singularity_core::bridge::RootBridge;
use crate::constants::{DEFAULT_PHONE_MOUNT_PATH, DEFAULT_ROOT_MOUNT_PATH, DEFAULT_ROOT_STORAGE_PORT};
use crate::error::{DaemonError, Result};
use crate::storage;
use crate::transport::{AdbTransport, AdbTunnel, SystemAdbTransport};

pub trait StorageMounter: Send + Sync {
    fn mount_fs(
        &self,
        serial: &str,
        remote_path: &str,
        mount_point: &Path,
        port: Option<u16>,
        no_server: bool,
    ) -> Result<()>;
}

pub struct MadbfsMounter;

impl StorageMounter for MadbfsMounter {
    fn mount_fs(
        &self,
        serial: &str,
        remote_path: &str,
        mount_point: &Path,
        port: Option<u16>,
        no_server: bool,
    ) -> Result<()> {
        storage::mount_phone_with_opts(serial, remote_path, mount_point, port, no_server)
    }
}

pub async fn mount_root_with(
    serial: &str,
    mount_point: &Path,
    root: &RootBridge,
    mounter: &dyn StorageMounter,
) -> Result<()> {
    root.start_root_storage_server(DEFAULT_ROOT_STORAGE_PORT)
        .await
        .map_err(|e| DaemonError::Storage(e.to_string()))?;
    mounter.mount_fs(serial, "/", mount_point, Some(DEFAULT_ROOT_STORAGE_PORT), true)
}

#[allow(clippy::too_many_arguments)]
pub async fn mount_phone_storage_with(
    serial: &str,
    mount_root: bool,
    root_bridge: Option<&RootBridge>,
    active_mounts: Arc<Mutex<Vec<PathBuf>>>,
    adb: &dyn AdbTransport,
    mounter: &dyn StorageMounter,
) -> Result<String> {
    storage::device::ensure_device_storage_ready_with(serial, adb).await?;

    let phone_mount = PathBuf::from(DEFAULT_PHONE_MOUNT_PATH);
    mounter.mount_fs(serial, "/sdcard", &phone_mount, None, false)?;

    let mut mounted_list = vec![phone_mount];
    if mount_root {
        if let Some(root) = root_bridge {
            let root_mount = PathBuf::from(DEFAULT_ROOT_MOUNT_PATH);
            match mount_root_with(serial, &root_mount, root, mounter).await {
                Ok(()) => mounted_list.push(root_mount),
                Err(e) => tracing::warn!(target: "storage_auto", error = %e, "Failed mounting / to /mnt/root"),
            }
        }
    }

    let mut guard = active_mounts.lock().await;
    *guard = mounted_list;
    Ok(guard.iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>().join(", "))
}

pub async fn mount_phone_storage(
    serial: &str,
    mount_root: bool,
    root_bridge: Option<&RootBridge>,
    active_mounts: Arc<Mutex<Vec<PathBuf>>>,
) -> Result<String> {
    mount_phone_storage_with(serial, mount_root, root_bridge, active_mounts, &SystemAdbTransport, &MadbfsMounter).await
}

#[allow(clippy::too_many_arguments)]
pub async fn auto_mount_phone_storage_with(
    serial: &str,
    has_root: bool,
    root_bridge: Option<&RootBridge>,
    auto_mount_enabled: bool,
    active_mounts: Arc<Mutex<Vec<PathBuf>>>,
    _storage_tunnel: Arc<Mutex<Option<AdbTunnel>>>,
    adb: &dyn AdbTransport,
    mounter: &dyn StorageMounter,
) -> Result<bool> {
    if !auto_mount_enabled {
        return Ok(false);
    }
    let serial = serial.trim();
    if serial.is_empty() || serial == "auto" {
        return Ok(false);
    }
    if !active_mounts.lock().await.is_empty() {
        return Ok(true);
    }
    mount_phone_storage_with(serial, has_root, root_bridge, active_mounts, adb, mounter).await?;
    Ok(true)
}

pub async fn auto_mount_phone_storage(
    serial: &str,
    has_root: bool,
    root_bridge: Option<&RootBridge>,
    auto_mount_enabled: bool,
    active_mounts: Arc<Mutex<Vec<PathBuf>>>,
    storage_tunnel: Arc<Mutex<Option<AdbTunnel>>>,
) -> Result<bool> {
    auto_mount_phone_storage_with(
        serial,
        has_root,
        root_bridge,
        auto_mount_enabled,
        active_mounts,
        storage_tunnel,
        &SystemAdbTransport,
        &MadbfsMounter,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use singularity_core::bridge::RootCommandRunner;

    struct FakeOnlineAdb;
    #[async_trait]
    impl AdbTransport for FakeOnlineAdb {
        async fn devices_list(&self) -> Result<String> { Ok(String::new()) }
        async fn device_state(&self, _s: &str) -> Result<String> { Ok("device".into()) }
        async fn forward_tcp(&self, _s: &str, _r: &str) -> Result<u16> { Ok(0) }
        async fn reverse_tcp(&self, _s: &str, _p: u16) -> Result<()> { Ok(()) }
        async fn push_file(&self, _s: &str, _l: &Path, _r: &str) -> Result<()> { Ok(()) }
    }

    struct FakeOfflineAdb;
    #[async_trait]
    impl AdbTransport for FakeOfflineAdb {
        async fn devices_list(&self) -> Result<String> { Ok(String::new()) }
        async fn device_state(&self, s: &str) -> Result<String> {
            Err(DaemonError::Storage(format!("Device {s} offline")))
        }
        async fn forward_tcp(&self, _s: &str, _r: &str) -> Result<u16> { Ok(0) }
        async fn reverse_tcp(&self, _s: &str, _p: u16) -> Result<()> { Ok(()) }
        async fn push_file(&self, _s: &str, _l: &Path, _r: &str) -> Result<()> { Ok(()) }
    }

    type MountCall = (String, PathBuf, Option<u16>, bool);

    struct RecordingMounter {
        calls: std::sync::Mutex<Vec<MountCall>>,
        fail_root: bool,
    }
    impl StorageMounter for RecordingMounter {
        fn mount_fs(&self, _s: &str, remote: &str, mp: &Path, port: Option<u16>, no_server: bool) -> Result<()> {
            if self.fail_root && remote == "/" {
                return Err(DaemonError::Storage("root mount failed".into()));
            }
            self.calls.lock().unwrap().push((remote.to_string(), mp.to_path_buf(), port, no_server));
            Ok(())
        }
    }

    struct RecordingRoot {
        cmds: tokio::sync::Mutex<Vec<String>>,
    }
    #[async_trait]
    impl RootCommandRunner for RecordingRoot {
        async fn exec_su(&self, command: &str) -> singularity_core::error::Result<String> {
            self.cmds.lock().await.push(command.to_string());
            Ok(String::new())
        }
    }

    #[tokio::test]
    async fn test_auto_mount_skipped_when_disabled() {
        let active_mounts = Arc::new(Mutex::new(Vec::new()));
        let storage_tunnel = Arc::new(Mutex::new(None));
        let mounter = RecordingMounter { calls: std::sync::Mutex::new(Vec::new()), fail_root: false };
        let res = auto_mount_phone_storage_with("127.0.0.1:5555", true, None, false, active_mounts.clone(), storage_tunnel, &FakeOfflineAdb, &mounter).await;
        assert!(!res.unwrap());
        assert!(active_mounts.lock().await.is_empty());
    }

    #[tokio::test]
    async fn test_auto_mount_skipped_when_serial_is_auto_or_empty() {
        let active_mounts = Arc::new(Mutex::new(Vec::new()));
        let storage_tunnel = Arc::new(Mutex::new(None));
        let mounter = RecordingMounter { calls: std::sync::Mutex::new(Vec::new()), fail_root: false };
        let res1 = auto_mount_phone_storage_with("auto", true, None, true, active_mounts.clone(), storage_tunnel.clone(), &FakeOfflineAdb, &mounter).await;
        assert!(!res1.unwrap());

        let res2 = auto_mount_phone_storage_with("", true, None, true, active_mounts.clone(), storage_tunnel, &FakeOfflineAdb, &mounter).await;
        assert!(!res2.unwrap());
    }

    #[tokio::test]
    async fn test_auto_mount_skipped_when_already_mounted() {
        let active_mounts = Arc::new(Mutex::new(vec![PathBuf::from("/mnt/phone"), PathBuf::from("/mnt/root")]));
        let storage_tunnel = Arc::new(Mutex::new(None));
        let mounter = RecordingMounter { calls: std::sync::Mutex::new(Vec::new()), fail_root: false };
        let res = auto_mount_phone_storage_with("127.0.0.1:5555", true, None, true, active_mounts, storage_tunnel, &FakeOfflineAdb, &mounter).await;
        assert!(res.unwrap());
    }

    #[tokio::test]
    async fn test_auto_mount_fails_gracefully_on_unreachable_serial() {
        let active_mounts = Arc::new(Mutex::new(Vec::new()));
        let storage_tunnel = Arc::new(Mutex::new(None));
        let mounter = RecordingMounter { calls: std::sync::Mutex::new(Vec::new()), fail_root: false };
        let res = auto_mount_phone_storage_with("127.0.0.1:59998", false, None, true, active_mounts.clone(), storage_tunnel, &FakeOfflineAdb, &mounter).await;
        assert!(res.is_err());
        assert!(active_mounts.lock().await.is_empty());
    }

    #[tokio::test]
    async fn auto_mount_mounts_phone_and_root_when_root_bridge_present() {
        let active_mounts = Arc::new(Mutex::new(Vec::new()));
        let storage_tunnel = Arc::new(Mutex::new(None));
        let root_runner = Arc::new(RecordingRoot { cmds: tokio::sync::Mutex::new(Vec::new()) });
        let root = RootBridge::with_runner(root_runner.clone());
        let mounter = RecordingMounter { calls: std::sync::Mutex::new(Vec::new()), fail_root: false };

        let ok = auto_mount_phone_storage_with("10.0.0.1:5555", true, Some(&root), true, active_mounts.clone(), storage_tunnel, &FakeOnlineAdb, &mounter).await.unwrap();
        assert!(ok);
        let mounts = active_mounts.lock().await.clone();
        assert_eq!(mounts, vec![PathBuf::from("/mnt/phone"), PathBuf::from("/mnt/root")]);
        let calls = mounter.calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[1], ("/".into(), PathBuf::from("/mnt/root"), Some(DEFAULT_ROOT_STORAGE_PORT), true));
        assert!(root_runner.cmds.lock().await[0].contains("--port 23238"));
    }

    #[tokio::test]
    async fn mount_phone_storage_keeps_phone_mount_when_root_mount_fails() {
        let active_mounts = Arc::new(Mutex::new(Vec::new()));
        let root = RootBridge::new();
        let mounter = RecordingMounter { calls: std::sync::Mutex::new(Vec::new()), fail_root: true };
        let res = mount_phone_storage_with("10.0.0.1:5555", true, Some(&root), active_mounts.clone(), &FakeOnlineAdb, &mounter).await.unwrap();
        assert_eq!(res, "/mnt/phone");
        assert_eq!(*active_mounts.lock().await, vec![PathBuf::from("/mnt/phone")]);
    }
}
