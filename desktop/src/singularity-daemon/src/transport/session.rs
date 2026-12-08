use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;
use tokio::process::{Child, Command};
use singularity_core::bridge::ShellBridge;
use crate::assets::SCRCPY_SERVER_REMOTE_PATH;
use crate::deployer::ServerDeployer;
use crate::error::{DaemonError, Result};
use super::adb_tunnel::AdbTunnel;
use super::runner::AdbShellRunner;

pub struct ScrcpySession {
    pub _tunnel: AdbTunnel,
    pub _process: Child,
    pub stream: TcpStream,
    pub device_name: String,
}

impl ScrcpySession {
    /// Ensures scrcpy-server.jar is deployed on device, launches server, and establishes TCP connection.
    pub async fn connect(serial: &str) -> Result<Self> {
        let _ = tokio::time::timeout(
            Duration::from_secs(3),
            ShellBridge::with_runner(Arc::new(AdbShellRunner::new(serial))).cleanup_clipboard_server(),
        ).await;
        Self::ensure_server_deployed(serial).await?;

        let tunnel = tokio::time::timeout(Duration::from_secs(4), AdbTunnel::open(serial, "scrcpy"))
            .await
            .map_err(|_| DaemonError::AdbTunnel("Timeout opening scrcpy ADB forward".into()))??;
        let shell_cmd = ServerDeployer::build_shell_command(true);

        tracing::info!(target: "scrcpy_session", serial = %serial, "Launching scrcpy-server process");
        let process = Command::new("adb")
            .args(["-s", serial, "shell", &shell_cmd])
            .kill_on_drop(true)
            .spawn()?;

        let (stream, device_name) = Self::connect_and_handshake_with_retry(tunnel.local_port()).await?;

        tracing::info!(target: "scrcpy_session", device_name = %device_name, "scrcpy-server session established");
        Ok(Self {
            _tunnel: tunnel,
            _process: process,
            stream,
            device_name,
        })
    }

    async fn ensure_server_deployed(serial: &str) -> Result<()> {
        let mut ls_cmd = Command::new("adb");
        ls_cmd.args(["-s", serial, "shell", &format!("ls {}", SCRCPY_SERVER_REMOTE_PATH)]).kill_on_drop(true);
        let check = tokio::time::timeout(Duration::from_secs(4), ls_cmd.output())
            .await
            .map_err(|_| DaemonError::AdbTunnel("Timeout checking remote scrcpy-server.jar".into()))??;

        if !check.status.success() {
            tracing::info!(target: "scrcpy_session", serial = %serial, "Server bytecode missing on device; deploying embedded asset");
            let temp_file = ServerDeployer::create_staging_file()?;
            let mut push_cmd = Command::new("adb");
            push_cmd.args(["-s", serial, "push", temp_file.path().to_str().unwrap(), SCRCPY_SERVER_REMOTE_PATH])
                .kill_on_drop(true);
            let push_status = tokio::time::timeout(Duration::from_secs(12), push_cmd.status())
                .await
                .map_err(|_| DaemonError::AdbTunnel("Timeout pushing scrcpy-server.jar".into()))??;

            if !push_status.success() {
                return Err(DaemonError::AdbTunnel("Failed to push scrcpy-server.jar to device".into()));
            }
        }
        Ok(())
    }

    async fn connect_and_handshake_with_retry(port: u16) -> Result<(TcpStream, String)> {
        let addr = format!("127.0.0.1:{}", port);
        for attempt in 1..=40 {
            let wait_ms = if attempt == 1 { 50 } else { 100 };
            tokio::time::sleep(Duration::from_millis(wait_ms)).await;
            let handshake = tokio::time::timeout(Duration::from_millis(1200), async {
                let mut stream = TcpStream::connect(&addr).await.ok()?;
                let mut dummy = [0u8; 1];
                stream.read_exact(&mut dummy).await.ok()?;
                if dummy[0] != 0 { return None; }
                let mut banner = [0u8; 64];
                stream.read_exact(&mut banner).await.ok()?;
                let device_name = parse_device_banner(&banner);
                Some((stream, device_name))
            }).await;
            if let Ok(Some((stream, name))) = handshake {
                return Ok((stream, name));
            }
            tracing::trace!(target: "scrcpy_session", attempt = attempt, "Retrying scrcpy connection and handshake on {}", addr);
        }
        Err(DaemonError::AdbTunnel(format!("Timeout connecting to scrcpy forward port {}", port)))
    }
}

/// Parses the 64-byte null-padded device name banner emitted by scrcpy-server.
pub fn parse_device_banner(banner: &[u8; 64]) -> String {
    let nul_pos = banner.iter().position(|&b| b == 0).unwrap_or(banner.len());
    String::from_utf8_lossy(&banner[..nul_pos]).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_device_banner_trims_null_bytes() {
        let mut banner = [0u8; 64];
        banner[..9].copy_from_slice(b"23049PCD8");
        assert_eq!(parse_device_banner(&banner), "23049PCD8");
    }

    #[test]
    fn parse_device_banner_handles_full_buffer_without_null() {
        let banner = [b'A'; 64];
        assert_eq!(parse_device_banner(&banner), "A".repeat(64));
    }
}
