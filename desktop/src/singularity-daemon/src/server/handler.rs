use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::sync::{Notify, RwLock};
use singularity_core::{CommandResponse, FeatureCommand, FeatureContext, FeatureRegistry, HostBridge};
use singularity_protocol::{IpcRequest, IpcResponse, PhoneNotification};
use crate::auth_cache::SharedAuthCache;
use crate::error::{DaemonError, Result};
use crate::server::{auth_handler, camera_handler, device_handler, find_handler, remount_handler, storage_handler};
use crate::transport::SharedDeviceBridge;

async fn dispatch_feature(
    feature: &str,
    action: &str,
    payload: serde_json::Value,
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
) -> IpcResponse {
    let dev_guard = device_bridge.read().await.clone();
    let ctx = FeatureContext::new(dev_guard.as_deref(), host_bridge);
    let cmd = FeatureCommand { target_feature: feature.into(), action: action.into(), payload };
    match registry.dispatch_command(&cmd, &ctx).await {
        Ok(CommandResponse::Ok(serde_json::Value::Null)) => IpcResponse::Ok,
        Ok(CommandResponse::Ok(val)) => IpcResponse::Custom(val),
        Ok(CommandResponse::Err(e)) => IpcResponse::Error(e),
        Ok(CommandResponse::Unsupported) => IpcResponse::Error(format!("Unsupported command {feature}.{action}")),
        Err(e) => IpcResponse::Error(e.to_string()),
    }
}

pub async fn handle_client(
    mut stream: UnixStream,
    registry: Arc<FeatureRegistry>,
    device_bridge: SharedDeviceBridge,
    host_bridge: Arc<HostBridge>,
    active_device: Arc<RwLock<String>>,
    auth_cache: SharedAuthCache,
    wake_supervisor: Arc<Notify>,
) -> Result<()> {
    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;
    let mut buf = vec![0u8; len];
    stream.read_exact(&mut buf).await?;

    let request: IpcRequest = serde_json::from_slice(&buf).map_err(|e| DaemonError::Protocol(e.into()))?;
    let response = route_request(&mut stream, request, &registry, &device_bridge, &host_bridge, &active_device, &auth_cache, &wake_supervisor).await?;

    let resp_bytes = serde_json::to_vec(&response).map_err(|e| DaemonError::Protocol(e.into()))?;
    stream.write_all(&(resp_bytes.len() as u32).to_be_bytes()).await?;
    stream.write_all(&resp_bytes).await?;
    stream.flush().await?;
    Ok(())
}

async fn route_request(
    stream: &mut UnixStream,
    request: IpcRequest,
    registry: &Arc<FeatureRegistry>,
    device_bridge: &SharedDeviceBridge,
    host_bridge: &Arc<HostBridge>,
    active_device: &Arc<RwLock<String>>,
    auth_cache: &SharedAuthCache,
    wake_supervisor: &Notify,
) -> Result<IpcResponse> {
    let r = match request {
        IpcRequest::GetStatus => IpcResponse::Status(registry.statuses()),
        IpcRequest::SetClipboard { text } => {
            dispatch_feature("clipboard", "set_clipboard", serde_json::json!({ "text": text }), registry, device_bridge, host_bridge).await
        }
        IpcRequest::AcceptCall => dispatch_feature("calling", "accept_call", serde_json::Value::Null, registry, device_bridge, host_bridge).await,
        IpcRequest::EndCall => dispatch_feature("calling", "end_call", serde_json::Value::Null, registry, device_bridge, host_bridge).await,
        IpcRequest::MountStorage { remote_path } => storage_handler::handle_mount_storage(registry, device_bridge, host_bridge, remote_path).await,
        IpcRequest::UnmountStorage => storage_handler::handle_unmount_storage(registry, device_bridge, host_bridge).await,
        IpcRequest::AuthenticateBiometric { reason, timeout_secs } => {
            auth_handler::handle_biometric(stream, reason, timeout_secs, auth_cache, device_bridge, registry, host_bridge).await?
        }
        IpcRequest::CancelBiometric => auth_handler::handle_cancel_biometric(device_bridge).await,
        IpcRequest::OpenUrl { url } => {
            dispatch_feature("browser", "open_url", serde_json::json!({ "url": url }), registry, device_bridge, host_bridge).await
        }
        IpcRequest::RemountSystem { read_write } => remount_handler::handle_remount(registry, device_bridge, host_bridge, read_write).await,
        IpcRequest::StartCamera { config } => camera_handler::handle_start_camera(registry, device_bridge, host_bridge, config).await,
        IpcRequest::StopCamera => camera_handler::handle_stop_camera(registry, device_bridge, host_bridge).await,
        IpcRequest::SetCameraTorch { enabled } => camera_handler::handle_set_torch(registry, device_bridge, host_bridge, enabled).await,
        IpcRequest::SetCameraZoom { zoom } => camera_handler::handle_set_zoom(registry, device_bridge, host_bridge, zoom).await,
        IpcRequest::SwitchCameraLens { lens } => camera_handler::handle_switch_lens(registry, device_bridge, host_bridge, lens).await,
        IpcRequest::GetCameraStatus => camera_handler::handle_get_status(registry, device_bridge, host_bridge).await,
        IpcRequest::ListDevices => device_handler::handle_list_devices(active_device).await,
        IpcRequest::SelectDevice { serial } => device_handler::handle_select_device(active_device, &serial, wake_supervisor).await,
        IpcRequest::PairDevice { serial } => device_handler::handle_pair_device(&serial, device_bridge).await,
        IpcRequest::UnpairDevice { serial } => device_handler::handle_unpair_device(&serial, device_bridge).await,
        IpcRequest::NotificationReply { id, text } => {
            dispatch_feature("notification", "reply", serde_json::json!({ "id": id, "text": text }), registry, device_bridge, host_bridge).await
        }
        IpcRequest::NotificationAction { id, action_id } => {
            dispatch_feature("notification", "action", serde_json::json!({ "id": id, "action_id": action_id }), registry, device_bridge, host_bridge).await
        }
        IpcRequest::ListNotifications => {
            match dispatch_feature("notification", "list", serde_json::Value::Null, registry, device_bridge, host_bridge).await {
                IpcResponse::Custom(v) => IpcResponse::Notifications(serde_json::from_value::<Vec<PhoneNotification>>(v).unwrap_or_default()),
                other => other,
            }
        }
        IpcRequest::FindDevice { ring } => find_handler::handle_find_device(ring, registry, device_bridge, host_bridge).await?,
        IpcRequest::SetRemoteInput { enabled } => match host_bridge.input().set_enabled(enabled).await {
            Ok(s) => IpcResponse::RemoteInputStatus(s),
            Err(e) => IpcResponse::Error(e.to_string()),
        },
        IpcRequest::ToggleRemoteInput => match host_bridge.input().toggle().await {
            Ok(s) => IpcResponse::RemoteInputStatus(s),
            Err(e) => IpcResponse::Error(e.to_string()),
        },
        IpcRequest::GetRemoteInputStatus => IpcResponse::RemoteInputStatus(host_bridge.input().status().await),
        IpcRequest::Custom { feature, action, payload } => {
            dispatch_feature(&feature, &action, payload, registry, device_bridge, host_bridge).await
        }
    };
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::new_shared_device_bridge;

    #[tokio::test]
    async fn dispatch_feature_routes_custom_commands_to_builtin_registry() {
        let reg = Arc::new(singularity_core::builtin_registry());
        let dev = new_shared_device_bridge();
        let host = Arc::new(HostBridge::noop());
        let resp = dispatch_feature("clipboard", "pause", serde_json::Value::Null, &reg, &dev, &host).await;
        assert!(matches!(resp, IpcResponse::Custom(v) if v.get("paused") == Some(&serde_json::json!(true))));
    }
}
