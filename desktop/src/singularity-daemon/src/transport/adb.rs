use async_trait::async_trait;
use std::path::Path;
use tokio::process::Command;
use crate::error::{DaemonError, Result};

/// Mockable transport interface for host-level `adb` control commands
/// (device listing, state checks, port forwarding/reversing, and file pushes).
#[async_trait]
pub trait AdbTransport: Send + Sync {
    async fn devices_list(&self) -> Result<String>;
    async fn device_state(&self, serial: &str) -> Result<String>;
    async fn forward_tcp(&self, serial: &str, remote: &str) -> Result<u16>;
    async fn reverse_tcp(&self, serial: &str, port: u16) -> Result<()>;
    async fn push_file(&self, serial: &str, local_path: &Path, remote_path: &str) -> Result<()>;
}

/// Real host `adb` CLI transport implementation.
#[derive(Debug, Default)]
pub struct SystemAdbTransport;

#[async_trait]
impl AdbTransport for SystemAdbTransport {
    async fn devices_list(&self) -> Result<String> {
        let out = Command::new("adb").args(["devices", "-l"]).output().await?;
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }

    async fn device_state(&self, serial: &str) -> Result<String> {
        let out = Command::new("adb").args(["-s", serial, "get-state"]).output().await?;
        if !out.status.success() {
            return Err(DaemonError::Storage(format!(
                "Device {} is not in valid state for ADB operations",
                serial
            )));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    async fn forward_tcp(&self, serial: &str, remote: &str) -> Result<u16> {
        let out = Command::new("adb")
            .args(["-s", serial, "forward", "tcp:0", remote])
            .output()
            .await?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(DaemonError::AdbTunnel(format!("Failed forward: {}", err.trim())));
        }
        crate::transport::adb_tunnel::parse_forward_port(&String::from_utf8_lossy(&out.stdout))
    }

    async fn reverse_tcp(&self, serial: &str, port: u16) -> Result<()> {
        let spec = format!("tcp:{port}");
        let status = Command::new("adb").args(["-s", serial, "reverse", &spec, &spec]).status().await?;
        if !status.success() {
            return Err(DaemonError::AdbTunnel(format!("Failed reverse tcp:{port}")));
        }
        Ok(())
    }

    async fn push_file(&self, serial: &str, local_path: &Path, remote_path: &str) -> Result<()> {
        let status = Command::new("adb")
            .args(["-s", serial, "push", local_path.to_str().unwrap_or(""), remote_path])
            .status()
            .await?;
        if !status.success() {
            return Err(DaemonError::AdbTunnel(format!("Failed pushing to {remote_path}")));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeAdb { state: String }

    #[async_trait]
    impl AdbTransport for FakeAdb {
        async fn devices_list(&self) -> Result<String> { Ok("List of devices attached\n".into()) }
        async fn device_state(&self, _s: &str) -> Result<String> { Ok(self.state.clone()) }
        async fn forward_tcp(&self, _s: &str, _r: &str) -> Result<u16> { Ok(40123) }
        async fn reverse_tcp(&self, _s: &str, _p: u16) -> Result<()> { Ok(()) }
        async fn push_file(&self, _s: &str, _l: &Path, _r: &str) -> Result<()> { Ok(()) }
    }

    #[tokio::test]
    async fn fake_adb_transport_returns_expected_state_and_port() {
        let adb = FakeAdb { state: "device".into() };
        assert_eq!(adb.device_state("s").await.unwrap(), "device");
        assert_eq!(adb.forward_tcp("s", "tcp:2830").await.unwrap(), 40123);
    }
}
