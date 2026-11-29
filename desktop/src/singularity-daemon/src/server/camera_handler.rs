use std::sync::Arc;
use singularity_core::{CommandResponse, FeatureCommand, FeatureContext, FeatureRegistry, HostBridge};
use singularity_protocol::{CameraConfig, CameraLens, CameraStatus, IpcResponse};
use crate::transport::SharedDeviceBridge;

async fn dispatch_camera(
    action: &str,
    payload: serde_json::Value,
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
) -> std::result::Result<serde_json::Value, String> {
    let dev_guard = device_bridge.read().await.clone();
    let ctx = FeatureContext::new(dev_guard.as_deref(), host_bridge);
    let cmd = FeatureCommand { target_feature: "camera".into(), action: action.into(), payload };
    match registry.dispatch_command(&cmd, &ctx).await {
        Ok(CommandResponse::Ok(v)) => Ok(v),
        Ok(CommandResponse::Err(e)) => Err(e),
        Ok(CommandResponse::Unsupported) => Err(format!("Unsupported camera action '{action}'")),
        Err(e) => Err(e.to_string()),
    }
}

pub async fn handle_start_camera(
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
    config: Option<CameraConfig>,
) -> IpcResponse {
    match dispatch_camera("start", serde_json::json!({ "config": config }), registry, device_bridge, host_bridge).await {
        Ok(val) => serde_json::from_value::<CameraStatus>(val).map(IpcResponse::CameraStatus)
            .unwrap_or_else(|e| IpcResponse::Error(format!("Invalid camera status: {e}"))),
        Err(e) => IpcResponse::Error(format!("Failed to start camera: {e}")),
    }
}

pub async fn handle_stop_camera(
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
) -> IpcResponse {
    match dispatch_camera("stop", serde_json::Value::Null, registry, device_bridge, host_bridge).await {
        Ok(_) => IpcResponse::Ok,
        Err(e) => IpcResponse::Error(format!("Failed to stop camera: {e}")),
    }
}

pub async fn handle_switch_lens(
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
    lens: CameraLens,
) -> IpcResponse {
    match dispatch_camera("lens", serde_json::json!({ "lens": lens }), registry, device_bridge, host_bridge).await {
        Ok(val) => serde_json::from_value::<CameraStatus>(val).map(IpcResponse::CameraStatus)
            .unwrap_or_else(|e| IpcResponse::Error(format!("Invalid camera status: {e}"))),
        Err(e) => IpcResponse::Error(format!("Failed to switch lens: {e}")),
    }
}

pub async fn handle_set_torch(
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
    enabled: bool,
) -> IpcResponse {
    match dispatch_camera("torch", serde_json::json!({ "enabled": enabled }), registry, device_bridge, host_bridge).await {
        Ok(_) => IpcResponse::Ok,
        Err(e) => IpcResponse::Error(e),
    }
}

pub async fn handle_set_zoom(
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
    zoom: f32,
) -> IpcResponse {
    match dispatch_camera("zoom", serde_json::json!({ "zoom": zoom }), registry, device_bridge, host_bridge).await {
        Ok(_) => IpcResponse::Ok,
        Err(e) => IpcResponse::Error(format!("Failed to set zoom: {e}")),
    }
}

pub async fn handle_get_status(
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
) -> IpcResponse {
    match dispatch_camera("status", serde_json::Value::Null, registry, device_bridge, host_bridge).await {
        Ok(val) => serde_json::from_value::<CameraStatus>(val).map(IpcResponse::CameraStatus)
            .unwrap_or_else(|e| IpcResponse::Error(format!("Invalid camera status: {e}"))),
        Err(e) => IpcResponse::Error(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::new_shared_device_bridge;

    #[tokio::test]
    async fn test_camera_status_and_zoom_through_registry() {
        let reg = Arc::new(singularity_core::builtin_registry());
        let dev = new_shared_device_bridge();
        let host = Arc::new(HostBridge::noop());

        let resp = handle_get_status(&reg, &dev, &host).await;
        assert!(matches!(resp, IpcResponse::CameraStatus(s) if !s.active && s.lens == CameraLens::Main));
        assert!(matches!(handle_set_zoom(&reg, &dev, &host, 2.0).await, IpcResponse::Ok));
    }
}
