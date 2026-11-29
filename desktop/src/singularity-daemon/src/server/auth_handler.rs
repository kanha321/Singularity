use std::sync::Arc;
use tokio::io::AsyncWriteExt;
use tokio::net::UnixStream;
use tokio::sync::RwLock;
use singularity_core::{DeviceBridge, FeatureContext, FeatureRegistry, HostBridge};
use singularity_protocol::{AppAuthRequest, AuthProgressEvent, IpcResponse};
use crate::auth_cache::SharedAuthCache;
use crate::error::{DaemonError, Result};
use crate::transport::SharedDeviceBridge;

pub async fn handle_biometric(
    stream: &mut UnixStream,
    reason: String,
    timeout_secs: u32,
    auth_cache: &SharedAuthCache,
    device_bridge: &SharedDeviceBridge,
    _registry: &Arc<FeatureRegistry>,
    _host_bridge: &Arc<HostBridge>,
) -> Result<IpcResponse> {
    tracing::info!(target: "ipc_server", %reason, timeout_secs, "Processing biometric request");
    let cache = auth_cache.read().await;
    let eff_timeout = if timeout_secs == 0 || timeout_secs == 15 {
        cache.get_effective_timeout(&reason)
    } else {
        timeout_secs
    };
    let (is_snoozed, is_denied) = (cache.is_snoozed(), cache.is_denied(&reason));
    drop(cache);

    if is_snoozed {
        return Ok(IpcResponse::AuthResult { success: false, reason: Some("Global snooze active".into()), failed_attempts: 0 });
    }
    if is_denied {
        return Ok(IpcResponse::AuthResult { success: false, reason: Some("Action policy is deny".into()), failed_attempts: 0 });
    }

    let device: Arc<DeviceBridge> = match wait_for_device_bridge(device_bridge, 6).await {
        Some(d) => d,
        None => return Ok(IpcResponse::AuthResult { success: false, reason: Some("No Android device detected on network".into()), failed_attempts: 0 }),
    };
    let app = match device.app() {
        Ok(a) => Arc::clone(a),
        Err(e) => return Ok(IpcResponse::AuthResult { success: false, reason: Some(e.to_string()), failed_attempts: 0 }),
    };

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<AuthProgressEvent>();
    let auth_fut = app.authenticate(AppAuthRequest { reason, timeout_secs: eff_timeout }, tx);
    tokio::pin!(auth_fut);

    loop {
        tokio::select! {
            Some(progress) = rx.recv() => {
                let resp_bytes = serde_json::to_vec(&IpcResponse::AuthProgress(progress))
                    .map_err(|e| DaemonError::Protocol(e.into()))?;
                stream.write_all(&(resp_bytes.len() as u32).to_be_bytes()).await?;
                stream.write_all(&resp_bytes).await?;
                stream.flush().await?;
            }
            res = &mut auth_fut => {
                return match res {
                    Ok(out) => Ok(IpcResponse::AuthResult {
                        success: out.success,
                        reason: out.reason,
                        failed_attempts: out.failed_attempts,
                    }),
                    Err(e) => Ok(IpcResponse::AuthResult {
                        success: false,
                        reason: Some(format!("Biometric error: {e}")),
                        failed_attempts: 0,
                    }),
                };
            }
        }
    }
}

async fn wait_for_device_bridge(slot: &SharedDeviceBridge, timeout_secs: u64) -> Option<Arc<DeviceBridge>> {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(timeout_secs);
    loop {
        if let Some(dev) = slot.read().await.clone() {
            return Some(dev);
        }
        if tokio::time::Instant::now() >= deadline {
            return None;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

pub async fn handle_cancel_biometric(device_bridge: &SharedDeviceBridge) -> IpcResponse {
    if let Some(dev) = device_bridge.read().await.clone() {
        if let Ok(app) = dev.app() {
            let _ = app.cancel_auth().await;
        }
    }
    IpcResponse::Ok
}

#[allow(dead_code)]
fn _keep_imports(_c: Option<&FeatureContext<'_>>, _a: Option<&RwLock<String>>) {}
