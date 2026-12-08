use std::path::Path;
use std::sync::Arc;
use tokio::sync::RwLock;
use singularity_core::bridge::{AppBridge, ShellBridge};
use singularity_protocol::{DeviceEntry, DevicePairingInfo, IpcResponse};
use crate::transport::{discovery, pairing, AdbShellRunner, AdbTransport, DaemonAppTransport, SharedDeviceBridge, SystemAdbTransport};

fn parse_adb_devices_l(stdout: &str, active_serial: &str) -> Vec<DeviceEntry> {
    let mut entries = Vec::new();
    for line in stdout.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 && parts[1] == "device" {
            let serial = parts[0].to_string();
            let model = parts.iter()
                .find(|p| p.starts_with("model:"))
                .and_then(|p| p.strip_prefix("model:"))
                .map(|s| s.to_string());
            let connection_type = if serial.contains(':') { "wifi".into() } else { "usb".into() };
            let is_active = serial == active_serial;
            let is_paired = pairing::is_device_paired(&serial, model.as_deref());
            entries.push(DeviceEntry {
                serial,
                model,
                connection_type,
                is_active,
                is_paired,
            });
        }
    }
    entries
}

pub async fn handle_list_devices_with(active_device: &Arc<RwLock<String>>, adb: &dyn AdbTransport) -> IpcResponse {
    let current_active = active_device.read().await.clone();
    let output = match adb.devices_list().await {
        Ok(o) => o,
        Err(e) => return IpcResponse::Error(format!("Failed running adb devices: {e}")),
    };
    IpcResponse::Devices(parse_adb_devices_l(&output, &current_active))
}

pub async fn handle_list_devices(active_device: &Arc<RwLock<String>>) -> IpcResponse {
    handle_list_devices_with(active_device, &SystemAdbTransport).await
}

pub async fn handle_select_device(
    active_device: &Arc<RwLock<String>>,
    serial: &str,
    wake_supervisor: &tokio::sync::Notify,
) -> IpcResponse {
    let trimmed = serial.trim();
    if trimmed.is_empty() {
        return IpcResponse::Error("Device serial cannot be empty".into());
    }
    crate::transport::device_resolver::reset_connect_cooldown(trimmed);
    *active_device.write().await = trimmed.to_string();
    pairing::set_preferred_device(trimmed);
    discovery::save_last_known_device(trimmed);
    wake_supervisor.notify_one();
    tracing::info!(target: "device_handler", serial = %trimmed, "Active device switched and set as preferred");
    IpcResponse::Ok
}

pub async fn sync_pair_with_app(
    app: &AppBridge,
    auth_path: Option<&Path>,
) -> std::result::Result<DevicePairingInfo, String> {
    let info = app.pair_device().await.map_err(|e| e.to_string())?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
    let dev = pairing::AuthorizedDevice {
        device_id: info.device_id.clone(),
        device_name: info.device_name.clone(),
        model: info.model.clone(),
        public_key: info.public_key.clone(),
        last_counter: 0,
        created_at: now,
        revoked: false,
    };
    let ok = match auth_path {
        Some(p) => pairing::save_authorized_device_to(p, dev),
        None => pairing::save_authorized_device(dev),
    };
    if !ok {
        return Err("Failed writing authorized_devices.json".into());
    }
    Ok(info)
}

async fn resolve_app_bridge(serial: &str, device_bridge: &SharedDeviceBridge) -> Arc<AppBridge> {
    if let Some(dev) = device_bridge.read().await.as_ref() {
        if dev.info.serial == serial {
            if let Ok(app) = dev.app() {
                return app.clone();
            }
        }
    }
    let shell = Arc::new(ShellBridge::with_runner(Arc::new(AdbShellRunner::new(serial))));
    Arc::new(AppBridge::with_transport(Arc::new(DaemonAppTransport::new(serial, shell))))
}

pub async fn handle_pair_device(serial: &str, device_bridge: &SharedDeviceBridge) -> IpcResponse {
    let trimmed = serial.trim();
    if trimmed.is_empty() {
        return IpcResponse::Error("Device serial cannot be empty".into());
    }
    pairing::add_paired_device(trimmed);
    let app = resolve_app_bridge(trimmed, device_bridge).await;
    match sync_pair_with_app(&app, None).await {
        Ok(info) => {
            tracing::info!(target: "device_handler", serial = %trimmed, device_id = %info.device_id, "Device paired and key synced");
            IpcResponse::Ok
        }
        Err(e) => {
            tracing::warn!(target: "device_handler", serial = %trimmed, error = %e, "Pair key sync failed");
            IpcResponse::Error(format!("Paired serial saved, but key sync failed: {e}"))
        }
    }
}

pub async fn clear_authorized_for_device(serial: &str, device_bridge: &SharedDeviceBridge, auth_path: Option<&Path>) {
    let remove = |ident: &str| match auth_path {
        Some(p) => { let _ = pairing::remove_authorized_device_from(p, ident); }
        None => { let _ = pairing::remove_authorized_device(ident); }
    };
    remove(serial);
    if let Some(dev) = device_bridge.read().await.as_ref() {
        if dev.info.serial == serial && !dev.info.model.is_empty() {
            remove(&dev.info.model);
        }
    }
}

pub async fn handle_unpair_device(serial: &str, device_bridge: &SharedDeviceBridge) -> IpcResponse {
    let trimmed = serial.trim();
    if trimmed.is_empty() {
        return IpcResponse::Error("Device serial cannot be empty".into());
    }
    pairing::remove_paired_device(trimmed);
    clear_authorized_for_device(trimmed, device_bridge, None).await;
    tracing::info!(target: "device_handler", serial = %trimmed, "Device removed from paired and authorized lists");
    IpcResponse::Ok
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use tokio::sync::mpsc::UnboundedSender;
    use singularity_core::bridge::AppTransport;
    use singularity_core::error::Result as CoreResult;
    use singularity_core::DeviceBridge;
    use singularity_protocol::{AppAuthOutcome, AppAuthRequest, AuthProgressEvent, DeviceInfo, InboundAppSync, OutboundAppSync};

    struct FakePairTransport(DevicePairingInfo);

    #[async_trait]
    impl AppTransport for FakePairTransport {
        async fn authenticate(&self, _r: AppAuthRequest, _tx: UnboundedSender<AuthProgressEvent>) -> CoreResult<AppAuthOutcome> { unreachable!() }
        async fn pair_device(&self) -> CoreResult<DevicePairingInfo> { Ok(self.0.clone()) }
        async fn cancel_auth(&self) -> CoreResult<()> { Ok(()) }
        async fn set_find_ring(&self, _r: bool) -> CoreResult<()> { Ok(()) }
        async fn exchange_session_sync(&self, _o: OutboundAppSync) -> CoreResult<InboundAppSync> { Ok(Default::default()) }
        async fn send_feature_message(&self, _f: &str, _a: &str, _p: serde_json::Value) -> CoreResult<()> { Ok(()) }
        async fn request_feature(&self, _f: &str, _a: &str, _p: serde_json::Value) -> CoreResult<serde_json::Value> { Ok(serde_json::Value::Null) }
    }

    #[test]
    fn parse_adb_devices_l_extracts_model_and_type() {
        let sample = "List of devices attached\n10.33.3.107:5555 device product:marble model:23049PCD8I\n";
        let entries = parse_adb_devices_l(sample, "10.33.3.107:5555");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].serial, "10.33.3.107:5555");
        assert_eq!(entries[0].model.as_deref(), Some("23049PCD8I"));
        assert_eq!(entries[0].connection_type, "wifi");
        assert!(entries[0].is_active);
    }

    #[tokio::test]
    async fn sync_pair_with_app_resyncs_key_and_resets_counter() {
        let path = std::env::temp_dir().join(format!("singularity_dh_pair_{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let stale = pairing::AuthorizedDevice {
            device_id: "23049PCD8I".into(), device_name: "Old".into(), model: Some("23049PCD8I".into()),
            public_key: "OLD_PK".into(), last_counter: 29, created_at: 1, revoked: false,
        };
        assert!(pairing::save_authorized_device_to(&path, stale));
        let app = AppBridge::with_transport(Arc::new(FakePairTransport(DevicePairingInfo {
            device_id: "23049PCD8I".into(), device_name: "POCO F5".into(),
            model: Some("23049PCD8I".into()), public_key: "NEW_PK".into(),
        })));
        let info = sync_pair_with_app(&app, Some(&path)).await.unwrap();
        assert_eq!(info.public_key, "NEW_PK");
        let saved: Vec<pairing::AuthorizedDevice> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].public_key, "NEW_PK");
        assert_eq!(saved[0].last_counter, 0);
        let _ = std::fs::remove_file(&path);
    }

    #[tokio::test]
    async fn clear_authorized_for_device_removes_by_bridge_model() {
        let path = std::env::temp_dir().join(format!("singularity_dh_unpair_{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        assert!(pairing::save_authorized_device_to(&path, pairing::AuthorizedDevice {
            device_id: "23049PCD8I".into(), device_name: "POCO F5".into(), model: Some("23049PCD8I".into()),
            public_key: "PK".into(), last_counter: 5, created_at: 1, revoked: false,
        }));
        let bridge = crate::transport::new_shared_device_bridge();
        let dev = DeviceBridge::unrooted(
            DeviceInfo { serial: "10.160.30.220:5555".into(), model: "23049PCD8I".into(), android_version: "16".into() },
            Arc::new(ShellBridge::new()), None,
        );
        *bridge.write().await = Some(Arc::new(dev));
        clear_authorized_for_device("10.160.30.220:5555", &bridge, Some(&path)).await;
        let saved: Vec<pairing::AuthorizedDevice> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(saved.is_empty());
        let _ = std::fs::remove_file(&path);
    }
}

