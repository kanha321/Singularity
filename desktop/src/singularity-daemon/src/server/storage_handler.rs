use std::sync::Arc;
use singularity_core::{CommandResponse, FeatureCommand, FeatureContext, FeatureRegistry, HostBridge};
use singularity_protocol::IpcResponse;
use crate::transport::SharedDeviceBridge;

pub async fn handle_mount_storage(
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
    remote_path: Option<String>,
) -> IpcResponse {
    let dev_guard = device_bridge.read().await.clone();
    let ctx = FeatureContext::new(dev_guard.as_deref(), host_bridge);
    let cmd = FeatureCommand {
        target_feature: "storage".into(),
        action: "mount".into(),
        payload: serde_json::json!({ "remote_path": remote_path }),
    };
    match registry.dispatch_command(&cmd, &ctx).await {
        Ok(CommandResponse::Ok(val)) => {
            let mount_point = val.get("mount_point").and_then(|v| v.as_str()).unwrap_or("/mnt/phone").to_string();
            IpcResponse::StorageMounted { mount_point }
        }
        Ok(CommandResponse::Err(e)) => IpcResponse::Error(e),
        Ok(CommandResponse::Unsupported) => IpcResponse::Error("Storage mount unsupported".into()),
        Err(e) => IpcResponse::Error(e.to_string()),
    }
}

pub async fn handle_unmount_storage(
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
) -> IpcResponse {
    let dev_guard = device_bridge.read().await.clone();
    let ctx = FeatureContext::new(dev_guard.as_deref(), host_bridge);
    let cmd = FeatureCommand {
        target_feature: "storage".into(),
        action: "unmount".into(),
        payload: serde_json::Value::Null,
    };
    match registry.dispatch_command(&cmd, &ctx).await {
        Ok(_) => IpcResponse::StorageUnmounted,
        Err(e) => IpcResponse::Error(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use singularity_core::bridge::{DeviceBridge, DeviceInfo, ShellBridge};
    use crate::transport::new_shared_device_bridge;

    #[tokio::test]
    async fn handle_mount_and_unmount_route_through_storage_feature() {
        let reg = Arc::new(singularity_core::builtin_registry());
        let host = Arc::new(HostBridge::noop());
        let slot = new_shared_device_bridge();
        let info = DeviceInfo { serial: "s".into(), model: "m".into(), android_version: "16".into() };
        *slot.write().await = Some(Arc::new(DeviceBridge::unrooted(info, Arc::new(ShellBridge::new()), None)));

        let mounted = handle_mount_storage(&reg, &slot, &host, None).await;
        assert!(matches!(mounted, IpcResponse::StorageMounted { mount_point } if mount_point == "/mnt/phone"));
        assert!(matches!(handle_unmount_storage(&reg, &slot, &host).await, IpcResponse::StorageUnmounted));
    }
}
