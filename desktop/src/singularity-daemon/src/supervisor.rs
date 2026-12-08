use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{watch, Notify, RwLock};
use singularity_core::bridge::{AppBridge, DeviceBridge, DeviceInfo, RootBridge, ShellBridge};
use singularity_core::HostBridge;
use singularity_protocol::constants::APP_PACKAGE_NAME;
use singularity_protocol::{DisconnectReason, SessionPhase};
use crate::clipboard::{ClipboardBridge, ClipboardSyncState};
use crate::display::DisplayBackend;
use crate::lifecycle::{spawn_session_heartbeat, SessionLifecycleCoordinator, SessionSnapshot};
use crate::scrcpy_control::ScrcpyControlHub;
use crate::transport::{
    resolve_active_device, AdbRootRunner, AdbShellRunner, ChannelClipboardSink, DaemonAppTransport,
    ScrcpySession, SharedDeviceBridge,
};

async fn wait_for_session_disconnect(rx: &mut watch::Receiver<SessionSnapshot>, gen: u64) -> DisconnectReason {
    loop {
        let snap = rx.borrow_and_update().clone();
        if snap.generation != gen { return DisconnectReason::DeviceSwitched; }
        if let SessionPhase::Disconnecting(reason) = snap.phase { return reason; }
        if matches!(snap.phase, SessionPhase::Disconnected) { return DisconnectReason::TransportClosed; }
        if rx.changed().await.is_err() { return DisconnectReason::DaemonShutdown; }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn start_supervisor(
    configured_address: String,
    reconnect_secs: u64,
    simulate_non_root: bool,
    auto_mount: bool,
    active_device: Arc<RwLock<String>>,
    coordinator: Arc<SessionLifecycleCoordinator>,
    device_bridge_slot: SharedDeviceBridge,
    host_bridge: Arc<HostBridge>,
    clip_sync: Arc<ClipboardSyncState>,
    display: Arc<dyn DisplayBackend>,
    dead_link_tx: watch::Sender<u64>,
    wake_supervisor: Arc<Notify>,
    scrcpy_hub: Arc<ScrcpyControlHub>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let bridge = ClipboardBridge::new(Arc::clone(&clip_sync), Arc::clone(&display));
        loop {
            let target_device = match resolve_active_device(&configured_address).await {
                Some(dev) => { *active_device.write().await = dev.clone(); dev }
                None => {
                    let sleep_dur = if configured_address == "auto" { Duration::from_millis(600) } else { Duration::from_secs(reconnect_secs) };
                    tokio::select! { _ = tokio::time::sleep(sleep_dur) => {}, _ = wake_supervisor.notified() => {} }
                    continue;
                }
            };

            tracing::info!(target: "daemon", target_device = %target_device, "Attempting connection to Android device");
            coordinator.begin_connecting(&target_device).await;
            match ScrcpySession::connect(&target_device).await {
                Ok(session) => {
                    let ScrcpySession { _tunnel: _scrcpy_tunnel, mut _process, stream, device_name } = session;
                    tracing::info!(target: "daemon", device = %device_name, "Phone highway online. Bi-directional clipboard sync engaged");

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
                        model: device_name,
                        android_version: "16 (Evolution X)".into(),
                    };
                    let device = Arc::new(DeviceBridge::new(info, root_bridge, shell_bridge, app_bridge));
                    *device_bridge_slot.write().await = Some(Arc::clone(&device));

                    let comp_dev = Arc::clone(&device);
                    tokio::spawn(async move { crate::companion::setup(&comp_dev).await; });
                    let perm_dev = Arc::clone(&device);
                    tokio::spawn(async move { let _ = perm_dev.shell().grant_notification_permissions(APP_PACKAGE_NAME).await; });

                    coordinator.mark_connected(&target_device, Arc::clone(&device)).await;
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

                    scrcpy_hub.set_serial(Some(target_device.clone())).await;
                    let mut session_rx = coordinator.subscribe();
                    let gen_id = session_rx.borrow_and_update().generation;
                    let hb_task = spawn_session_heartbeat(target_device.clone(), Arc::clone(&coordinator));
                    let dead_link_rx = dead_link_tx.subscribe();
                    let (read_half, write_half) = stream.into_split();
                    let reason = tokio::select! {
                        res = bridge.run(read_half, write_half, dead_link_rx, Arc::clone(&scrcpy_hub)) => {
                            if let Err(e) = res { tracing::warn!(target: "daemon", error = %e, "Clipboard bridge session terminated"); }
                            DisconnectReason::TransportClosed
                        }
                        status = _process.wait() => {
                            tracing::warn!(target: "daemon", ?status, "scrcpy-server process exited, tearing down session");
                            DisconnectReason::TransportClosed
                        }
                        r = wait_for_session_disconnect(&mut session_rx, gen_id) => r,
                    };
                    hb_task.abort();
                    scrcpy_hub.detach().await;
                    coordinator.disconnect(reason).await;

                    let comp_serial = target_device.clone();
                    tokio::spawn(async move { crate::companion::disconnect_cleanup(&comp_serial, false).await; });
                    let _ = device.shutdown().await;
                    *device_bridge_slot.write().await = None;
                    if configured_address == "auto" { *active_device.write().await = "auto".to_string(); }
                }
                Err(e) => {
                    coordinator.disconnect(DisconnectReason::TransportClosed).await;
                    tracing::warn!(target: "daemon", error = %e, retry_in_sec = reconnect_secs, "Failed connecting to target device, will retry");
                }
            }
            let sleep_dur = if configured_address == "auto" { Duration::from_millis(600) } else { Duration::from_secs(reconnect_secs) };
            tokio::select! { _ = tokio::time::sleep(sleep_dur) => {}, _ = wake_supervisor.notified() => {} }
        }
    })
}
