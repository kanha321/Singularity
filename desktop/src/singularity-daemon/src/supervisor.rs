use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{watch, RwLock};
use singularity_core::bridge::{AppBridge, DeviceBridge, DeviceInfo, RootBridge, ShellBridge};
use singularity_core::{FeatureRegistry, HostBridge};
use singularity_protocol::constants::APP_PACKAGE_NAME;
use crate::clipboard::{ClipboardBridge, ClipboardSyncState};
use crate::display::DisplayBackend;
use crate::transport::{
    resolve_active_device, AdbRootRunner, AdbShellRunner, ChannelClipboardSink, DaemonAppTransport,
    ScrcpySession, SharedDeviceBridge,
};

#[allow(clippy::too_many_arguments)]
pub fn start_supervisor(
    configured_address: String,
    reconnect_secs: u64,
    simulate_non_root: bool,
    auto_mount: bool,
    active_device: Arc<RwLock<String>>,
    registry: Arc<FeatureRegistry>,
    device_bridge_slot: SharedDeviceBridge,
    host_bridge: Arc<HostBridge>,
    clip_sync: Arc<ClipboardSyncState>,
    display: Arc<dyn DisplayBackend>,
    dead_link_tx: watch::Sender<u64>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let bridge = ClipboardBridge::new(Arc::clone(&clip_sync), Arc::clone(&display));
        loop {
            let target_device = match resolve_active_device(&configured_address).await {
                Some(dev) => { *active_device.write().await = dev.clone(); dev }
                None => {
                    let sleep_dur = if configured_address == "auto" { Duration::from_millis(600) } else { Duration::from_secs(reconnect_secs) };
                    tokio::time::sleep(sleep_dur).await;
                    continue;
                }
            };

            tracing::info!(target: "daemon", target_device = %target_device, "Attempting connection to Android device");
            match ScrcpySession::connect(&target_device).await {
                Ok(session) => {
                    tracing::info!(target: "daemon", device = %session.device_name, "Phone highway online. Bi-directional clipboard sync engaged");

                    let shell_runner = Arc::new(AdbShellRunner::new(&target_device));
                    let clip_sink = Arc::new(ChannelClipboardSink::new());
                    let shell_bridge = Arc::new(ShellBridge::with_runner_and_clipboard(shell_runner, clip_sink));
                    let root_bridge = if simulate_non_root {
                        None
                    } else {
                        let candidate = Arc::new(RootBridge::with_runner(Arc::new(AdbRootRunner::new(&target_device))));
                        if candidate.check_root_available().await.unwrap_or(false) { Some(candidate) } else { None }
                    };
                    let app_bridge = Some(Arc::new(AppBridge::with_transport(Arc::new(
                        DaemonAppTransport::new(&target_device, Arc::clone(&shell_bridge)),
                    ))));
                    let info = DeviceInfo {
                        serial: target_device.clone(),
                        model: session.device_name.clone(),
                        android_version: "16 (Evolution X)".into(),
                    };
                    let device = Arc::new(DeviceBridge::new(info, root_bridge, shell_bridge, app_bridge));
                    *device_bridge_slot.write().await = Some(Arc::clone(&device));

                    let comp_dev = Arc::clone(&device);
                    tokio::spawn(async move { crate::companion::setup(&comp_dev).await; });
                    let perm_dev = Arc::clone(&device);
                    tokio::spawn(async move {
                        let _ = perm_dev.shell().grant_notification_permissions(APP_PACKAGE_NAME).await;
                    });

                    registry.on_connected(&device, &host_bridge).await;
                    if auto_mount {
                        let serial = device.info.serial.clone();
                        let has_root = device.has_root();
                        let hb = Arc::clone(&host_bridge);
                        tokio::spawn(async move {
                            if let Err(e) = hb.storage().auto_mount(&serial, has_root).await {
                                tracing::warn!(target: "daemon", error = %e, "Background auto-mount phone storage failed");
                            }
                        });
                    }

                    let dead_link_rx = dead_link_tx.subscribe();
                    let (read_half, write_half) = session.stream.into_split();
                    if let Err(e) = bridge.run(read_half, write_half, dead_link_rx).await {
                        tracing::warn!(target: "daemon", error = %e, "Clipboard bridge session terminated");
                    }

                    let comp_serial = target_device.clone();
                    tokio::spawn(async move { crate::companion::disconnect_cleanup(&comp_serial, false).await; });
                    registry.on_disconnected(&host_bridge).await;
                    let _ = device.shutdown().await;
                    *device_bridge_slot.write().await = None;
                    if configured_address == "auto" { *active_device.write().await = "auto".to_string(); }
                }
                Err(e) => {
                    tracing::warn!(target: "daemon", error = %e, retry_in_sec = reconnect_secs, "Failed connecting to target device, will retry");
                }
            }
            let sleep_dur = if configured_address == "auto" { Duration::from_millis(600) } else { Duration::from_secs(reconnect_secs) };
            tokio::time::sleep(sleep_dur).await;
        }
    })
}
