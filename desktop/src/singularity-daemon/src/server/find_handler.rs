use std::sync::Arc;
use singularity_core::{CommandResponse, FeatureCommand, FeatureContext, FeatureRegistry, HostBridge};
use singularity_protocol::IpcResponse;
use crate::error::Result;
use crate::transport::SharedDeviceBridge;

pub async fn handle_find_device(
    ring: bool,
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
) -> Result<IpcResponse> {
    let dev_guard = device_bridge.read().await.clone();
    let ctx = FeatureContext::new(dev_guard.as_deref(), host_bridge);
    let cmd = FeatureCommand {
        target_feature: "find".into(),
        action: if ring { "ring".into() } else { "stop".into() },
        payload: serde_json::json!({ "ring": ring }),
    };
    match registry.dispatch_command(&cmd, &ctx).await {
        Ok(CommandResponse::Ok(_)) => Ok(IpcResponse::FindDeviceResult { ringing: ring }),
        Ok(CommandResponse::Err(e)) => Ok(IpcResponse::Error(e)),
        Ok(CommandResponse::Unsupported) => Ok(IpcResponse::Error("Find feature unsupported".into())),
        Err(e) => Ok(IpcResponse::Error(e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::new_shared_device_bridge;

    #[tokio::test]
    async fn handle_find_device_routes_through_feature_registry() {
        let reg = Arc::new(singularity_core::builtin_registry());
        let dev = new_shared_device_bridge();
        let host = Arc::new(HostBridge::noop());
        let res = handle_find_device(true, &reg, &dev, &host).await.unwrap();
        assert!(matches!(res, IpcResponse::FindDeviceResult { ringing: true }));
    }
}
