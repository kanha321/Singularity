use std::path::PathBuf;
use crate::error::{CoreError, Result};
use crate::feature::FeatureContext;
use crate::features::storage::config::{canonical_remote_path, StorageConfig};
use crate::features::storage::state::StorageState;
use crate::host::HostBridge;

pub fn resolve_mount_point(config: &StorageConfig) -> PathBuf {
    config.mount_point.clone()
}

pub async fn handle_mount(
    remote_path: Option<String>,
    config: &StorageConfig,
    state: &mut StorageState,
    ctx: &FeatureContext<'_>,
) -> Result<String> {
    let device = ctx.require_device()?;
    if !device.shell().is_device_ready().await? {
        return Err(CoreError::BridgeFailure {
            bridge: "ShellBridge",
            message: "Android device shell is not ready for storage mount".into(),
        });
    }

    let canonical = remote_path.as_deref().map(canonical_remote_path);
    if canonical.as_deref() == Some("/") && !device.has_root() {
        return Err(CoreError::BridgeUnavailable("RootBridge"));
    }

    let mounted = ctx
        .host
        .storage()
        .mount(&device.info.serial, canonical.clone(), device.has_root())
        .await?;
    let effective_remote = canonical.unwrap_or_else(|| config.remote_path.clone());
    state.set_mounted(PathBuf::from(&mounted), effective_remote);
    Ok(mounted)
}

pub async fn handle_unmount(state: &mut StorageState, host: &HostBridge) -> Result<()> {
    host.storage().unmount().await?;
    state.set_unmounted();
    Ok(())
}

pub async fn handle_remount(read_write: bool, ctx: &FeatureContext<'_>) -> Result<String> {
    let device = ctx.require_device()?;
    let root = device.root()?;
    root.remount_system(read_write).await?;
    Ok(if read_write { "read-write (rw)".into() } else { "read-only (ro)".into() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use crate::bridge::{DeviceBridge, DeviceInfo, RootBridge, ShellBridge};

    #[tokio::test]
    async fn handle_mount_rejects_root_path_on_unrooted_device() {
        let info = DeviceInfo { serial: "dev".into(), model: "POCO".into(), android_version: "16".into() };
        let unrooted = DeviceBridge::unrooted(info.clone(), Arc::new(ShellBridge::new()), None);
        let host = HostBridge::noop();
        let cfg = StorageConfig::default();
        let mut state = StorageState::new();

        let err = handle_mount(Some("/".into()), &cfg, &mut state, &FeatureContext::new(Some(&unrooted), &host)).await;
        assert!(err.is_err());

        let rooted = DeviceBridge::new(info, Some(Arc::new(RootBridge::new())), Arc::new(ShellBridge::new()), None);
        let res = handle_mount(Some("/".into()), &cfg, &mut state, &FeatureContext::new(Some(&rooted), &host)).await.unwrap();
        assert_eq!(res, "/mnt/root");
        assert!(state.is_mounted);
    }

    #[tokio::test]
    async fn handle_remount_requires_root_bridge() {
        let info = DeviceInfo { serial: "dev".into(), model: "POCO".into(), android_version: "16".into() };
        let unrooted = DeviceBridge::unrooted(info.clone(), Arc::new(ShellBridge::new()), None);
        let host = HostBridge::noop();
        assert!(handle_remount(true, &FeatureContext::new(Some(&unrooted), &host)).await.is_err());

        let rooted = DeviceBridge::new(info, Some(Arc::new(RootBridge::new())), Arc::new(ShellBridge::new()), None);
        let msg = handle_remount(false, &FeatureContext::new(Some(&rooted), &host)).await.unwrap();
        assert_eq!(msg, "read-only (ro)");
    }
}
