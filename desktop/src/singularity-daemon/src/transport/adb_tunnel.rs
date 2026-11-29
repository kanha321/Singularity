use std::path::{Path, PathBuf};
use tokio::process::Command;
use crate::error::{DaemonError, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub enum TunnelTarget {
    Tcp(u16),
    Unix(PathBuf),
}

/// Manages an active ADB forwarding tunnel (TCP loopback or UNIX domain socket).
#[derive(Debug)]
pub struct AdbTunnel {
    serial: String,
    target: TunnelTarget,
    auto_cleanup: bool,
}

impl AdbTunnel {
    pub async fn cleanup_unix(serial: &str, abstract_socket: &str) {
        let uid = unsafe { libc::getuid() };
        let name = abstract_socket.strip_prefix("singularity_").unwrap_or(abstract_socket);
        let socket_path = PathBuf::from(format!("/run/user/{}/singularity_{}.sock", uid, name));
        let _ = std::fs::remove_file(&socket_path);
        let _ = Command::new("adb")
            .args(["-s", serial, "forward", "--remove", &format!("localfilesystem:{}", socket_path.display())])
            .status()
            .await;
        tracing::debug!(target: "adb_tunnel", serial = %serial, "Cleaned up ADB UNIX forward & socket");
    }

    /// Connects to a local UNIX domain socket forward, establishing the forward rule if not active.
    pub async fn connect_unix(serial: &str, abstract_socket: &str) -> Result<tokio::net::UnixStream> {
        let uid = unsafe { libc::getuid() };
        let name = abstract_socket.strip_prefix("singularity_").unwrap_or(abstract_socket);
        let socket_path = PathBuf::from(format!("/run/user/{}/singularity_{}.sock", uid, name));

        if socket_path.exists() {
            if let Ok(stream) = tokio::net::UnixStream::connect(&socket_path).await {
                return Ok(stream);
            }
            Self::cleanup_unix(serial, abstract_socket).await;
        }

        let output = Command::new("adb")
            .args(["-s", serial, "forward", &format!("localfilesystem:{}", socket_path.display()), &format!("localabstract:{}", abstract_socket)])
            .output().await?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(DaemonError::AdbTunnel(format!("Failed forward: {}", stderr.trim())));
        }
        tracing::info!(target: "adb_tunnel", serial = %serial, socket = %socket_path.display(), "ADB UNIX forward established");
        tokio::net::UnixStream::connect(&socket_path).await
            .map_err(|e| DaemonError::AdbTunnel(format!("Failed connecting to AppBridge socket: {}", e)))
    }

    /// Establishes dynamic port forwarding over ADB to a target device abstract socket (tcp:0 -> localabstract:NAME).
    pub async fn open(serial: &str, abstract_socket: &str) -> Result<Self> {
        Self::open_remote(serial, &format!("localabstract:{abstract_socket}")).await
    }

    /// Establishes dynamic port forwarding over ADB to a target device TCP loopback port (tcp:0 -> tcp:PORT).
    pub async fn open_tcp(serial: &str, remote_port: u16) -> Result<Self> {
        Self::open_remote(serial, &format!("tcp:{remote_port}")).await
    }

    async fn open_remote(serial: &str, remote_spec: &str) -> Result<Self> {
        let output = Command::new("adb")
            .args(["-s", serial, "forward", "tcp:0", remote_spec])
            .output().await?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(DaemonError::AdbTunnel(format!("Failed forward: {}", stderr.trim())));
        }
        let port = parse_forward_port(&String::from_utf8_lossy(&output.stdout))?;
        tracing::info!(target: "adb_tunnel", serial = %serial, port = port, remote = %remote_spec, "ADB port forward established");
        Ok(Self { serial: serial.to_string(), target: TunnelTarget::Tcp(port), auto_cleanup: true })
    }

    pub fn local_port(&self) -> u16 {
        match &self.target {
            TunnelTarget::Tcp(port) => *port,
            TunnelTarget::Unix(_) => 0,
        }
    }

    #[allow(dead_code)]
    pub fn socket_path(&self) -> Option<&Path> {
        match &self.target {
            TunnelTarget::Unix(path) => Some(path.as_path()),
            TunnelTarget::Tcp(_) => None,
        }
    }

    #[allow(dead_code)]
    pub fn serial(&self) -> &str {
        &self.serial
    }
}

impl Drop for AdbTunnel {
    fn drop(&mut self) {
        if !self.auto_cleanup {
            return;
        }
        let target_str = match &self.target {
            TunnelTarget::Tcp(port) if *port != 0 => format!("tcp:{}", port),
            TunnelTarget::Unix(path) => {
                let _ = std::fs::remove_file(path);
                format!("localfilesystem:{}", path.display())
            }
            _ => return,
        };
        let _ = std::process::Command::new("adb")
            .args(["-s", &self.serial, "forward", "--remove", &target_str])
            .status();
    }
}

/// Parses the numeric port from the output of `adb forward tcp:0 ...`
pub fn parse_forward_port(output: &str) -> Result<u16> {
    output
        .trim()
        .lines()
        .next()
        .ok_or_else(|| DaemonError::AdbTunnel("Empty ADB forward output".into()))?
        .parse::<u16>()
        .map_err(|e| DaemonError::AdbTunnel(format!("Invalid port '{}': {}", output.trim(), e)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_forward_port_extracts_clean_integer() {
        assert_eq!(parse_forward_port("42007\n").unwrap(), 42007);
    }

    #[test]
    fn parse_forward_port_rejects_error_strings() {
        assert!(parse_forward_port("error: device not found\n").is_err());
    }

    #[test]
    fn tunnel_target_accessors_match_type() {
        let tcp = AdbTunnel { serial: "test".into(), target: TunnelTarget::Tcp(42007), auto_cleanup: false };
        assert_eq!(tcp.local_port(), 42007);
        assert_eq!(tcp.socket_path(), None);
    }
}
