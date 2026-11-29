use std::sync::Arc;
use singularity_core::{CommandResponse, FeatureCommand, FeatureContext, FeatureRegistry, HostBridge};
use singularity_protocol::IpcResponse;
use crate::transport::SharedDeviceBridge;

pub async fn handle_remount(
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
    read_write: bool,
) -> IpcResponse {
    let dev_guard = device_bridge.read().await.clone();
    let ctx = FeatureContext::new(dev_guard.as_deref(), host_bridge);
    let cmd = FeatureCommand {
        target_feature: "storage".into(),
        action: "remount".into(),
        payload: serde_json::json!({ "read_write": read_write }),
    };
    match registry.dispatch_command(&cmd, &ctx).await {
        Ok(CommandResponse::Ok(val)) => IpcResponse::Custom(val),
        Ok(CommandResponse::Err(e)) => IpcResponse::Error(e),
        Ok(CommandResponse::Unsupported) => IpcResponse::Error("Remount action unsupported".into()),
        Err(e) => IpcResponse::Error(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use singularity_core::bridge::{DeviceBridge, DeviceInfo, RootBridge, ShellBridge};
    use crate::transport::new_shared_device_bridge;

    #[tokio::test]
    async fn test_remount_rejects_unrooted_device_and_accepts_rooted() {
        let reg = Arc::new(singularity_core::builtin_registry());
        let host = Arc::new(HostBridge::noop());
        let info = DeviceInfo { serial: "test".into(), model: "m".into(), android_version: "16".into() };

        let slot = new_shared_device_bridge();
        *slot.write().await = Some(Arc::new(DeviceBridge::unrooted(info.clone(), Arc::new(ShellBridge::new()), None)));
        let resp = handle_remount(&reg, &slot, &host, true).await;
        assert!(matches!(resp, IpcResponse::Error(e) if e.contains("RootBridge")));

        *slot.write().await = Some(Arc::new(DeviceBridge::new(info, Some(Arc::new(RootBridge::new())), Arc::new(ShellBridge::new()), None)));
        let ok = handle_remount(&reg, &slot, &host, false).await;
        assert!(matches!(ok, IpcResponse::Custom(v) if v == "read-only (ro)"));
    }
}
