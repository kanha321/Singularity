use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use singularity_core::DeviceBridge;
use crate::assets;
use crate::transport::{AdbTransport, AdbTunnel, SystemAdbTransport};

pub async fn ensure_deployed(device: &DeviceBridge, adb: &dyn AdbTransport) -> bool {
    ensure_deployed_with_force(device, adb, false).await
}

async fn ensure_deployed_with_force(device: &DeviceBridge, adb: &dyn AdbTransport, force: bool) -> bool {
    if !force && device.shell().check_path_exists(assets::COMPANION_REMOTE_PATH).await.unwrap_or(false) {
        return true;
    }
    let temp = match tempfile::NamedTempFile::new() {
        Ok(t) => t,
        Err(_) => return false,
    };
    if std::fs::write(temp.path(), assets::COMPANION_BYTES).is_err() {
        return false;
    }
    adb.push_file(&device.info.serial, temp.path(), assets::COMPANION_REMOTE_PATH).await.is_ok()
}

pub async fn launch(device: &DeviceBridge) -> bool {
    device.shell().launch_companion_dex(assets::COMPANION_REMOTE_PATH).await.is_ok()
}

pub async fn send_command(serial: &str, req: &str) -> Option<String> {
    let tunnel = AdbTunnel::open_tcp(serial, assets::COMPANION_PORT).await.ok()?;
    let port = tunnel.local_port();
    tokio::time::timeout(Duration::from_millis(800), async {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.ok()?;
        stream.write_all(format!("{}\n", req).as_bytes()).await.ok()?;
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).await.ok()?;
        Some(line)
    })
    .await
    .ok()
    .flatten()
}

pub async fn ping(serial: &str) -> bool {
    send_command(serial, "{\"action\":\"ping\"}").await.map(|r| r.contains("\"ok\":true")).unwrap_or(false)
}

pub async fn ping_v2(serial: &str) -> bool {
    send_command(serial, "{\"action\":\"ping\"}").await.is_some_and(|r| r.contains("\"ok\":true") && r.contains("\"v\":2"))
}

pub fn parse_audio_pids(resp: &str) -> Option<Vec<u32>> {
    let v: serde_json::Value = serde_json::from_str(resp.trim()).ok()?;
    let arr = v.get("audio_pids")?.as_array()?;
    Some(arr.iter().filter_map(|n| n.as_u64().map(|x| x as u32)).collect())
}

pub async fn has_live_audio_server(serial: &str) -> Option<bool> {
    let resp = send_command(serial, "{\"action\":\"status\"}").await?;
    parse_audio_pids(&resp).map(|pids| !pids.is_empty())
}

pub async fn kill_audio(serial: &str) -> Option<String> {
    send_command(serial, "{\"action\":\"kill_audio\"}").await
}

pub async fn disconnect_cleanup(serial: &str, app_foreground: bool) -> Option<String> {
    let req = format!("{{\"action\":\"disconnect_cleanup\",\"app_foreground\":{}}}", app_foreground);
    send_command(serial, &req).await
}

pub async fn setup(device: &DeviceBridge) {
    let adb = SystemAdbTransport;
    if ping_v2(&device.info.serial).await {
        tracing::info!(target: "companion", "Companion v2 already active on device");
        return;
    }
    if !ensure_deployed_with_force(device, &adb, true).await {
        tracing::warn!(target: "companion", "Failed to deploy companion DEX");
        return;
    }
    launch(device).await;
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_millis(120)).await;
        if ping_v2(&device.info.serial).await {
            tracing::info!(target: "companion", "Companion v2 started and verified");
            return;
        }
    }
    tracing::warn!(target: "companion", "Companion launched but ping timed out");
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::path::Path;
    use std::sync::Arc;
    use singularity_core::bridge::{DeviceInfo, ShellBridge};

    struct FakeAdb;
    #[async_trait]
    impl AdbTransport for FakeAdb {
        async fn devices_list(&self) -> crate::error::Result<String> { Ok(String::new()) }
        async fn device_state(&self, _s: &str) -> crate::error::Result<String> { Ok("device".into()) }
        async fn forward_tcp(&self, _s: &str, _r: &str) -> crate::error::Result<u16> { Ok(12345) }
        async fn reverse_tcp(&self, _s: &str, _p: u16) -> crate::error::Result<()> { Ok(()) }
        async fn push_file(&self, _s: &str, _l: &Path, _r: &str) -> crate::error::Result<()> { Ok(()) }
    }

    #[tokio::test]
    async fn ensure_deployed_checks_shell_bridge_without_real_adb() {
        let info = DeviceInfo { serial: "s".into(), model: "m".into(), android_version: "16".into() };
        let device = DeviceBridge::unrooted(info, Arc::new(ShellBridge::new()), None);
        assert!(ensure_deployed(&device, &FakeAdb).await);
        assert!(launch(&device).await);
    }

    #[test]
    fn parse_audio_pids_extracts_active_and_empty_lists() {
        assert_eq!(parse_audio_pids(r#"{"ok":true,"audio_pids":[29534],"uptime_ms":500}"#), Some(vec![29534]));
        assert_eq!(parse_audio_pids(r#"{"ok":true,"audio_pids":[]}"#), Some(vec![]));
        assert_eq!(parse_audio_pids("not-json"), None);
    }
}
