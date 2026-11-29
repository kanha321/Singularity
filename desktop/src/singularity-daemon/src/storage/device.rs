use crate::error::{DaemonError, Result};
use crate::transport::{AdbTransport, SystemAdbTransport};

pub async fn ensure_device_storage_ready_with(serial: &str, adb: &dyn AdbTransport) -> Result<()> {
    let trimmed = serial.trim();
    if trimmed.is_empty() || trimmed == "auto" {
        return Err(DaemonError::Storage("No valid device serial provided".into()));
    }

    let state_str = adb.device_state(trimmed).await?;
    if !state_str.trim().eq_ignore_ascii_case("device") {
        return Err(DaemonError::Storage(format!(
            "Device {} is in state '{}', expected 'device'",
            trimmed,
            state_str.trim()
        )));
    }
    Ok(())
}

pub async fn ensure_device_storage_ready(serial: &str) -> Result<()> {
    ensure_device_storage_ready_with(serial, &SystemAdbTransport).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::path::Path;

    struct FakeAdb { state: Result<String> }

    #[async_trait]
    impl AdbTransport for FakeAdb {
        async fn devices_list(&self) -> Result<String> { Ok(String::new()) }
        async fn device_state(&self, _s: &str) -> Result<String> {
            match &self.state {
                Ok(s) => Ok(s.clone()),
                Err(e) => Err(DaemonError::Storage(e.to_string())),
            }
        }
        async fn forward_tcp(&self, _s: &str, _r: &str) -> Result<u16> { Ok(0) }
        async fn reverse_tcp(&self, _s: &str, _p: u16) -> Result<()> { Ok(()) }
        async fn push_file(&self, _s: &str, _l: &Path, _r: &str) -> Result<()> { Ok(()) }
    }

    #[tokio::test]
    async fn ensure_device_storage_ready_checks_adb_state_offline() {
        let ready = FakeAdb { state: Ok("device".into()) };
        assert!(ensure_device_storage_ready_with("10.0.0.1:5555", &ready).await.is_ok());

        let offline = FakeAdb { state: Ok("offline".into()) };
        assert!(ensure_device_storage_ready_with("10.0.0.1:5555", &offline).await.is_err());

        let err = FakeAdb { state: Err(DaemonError::Storage("not found".into())) };
        assert!(ensure_device_storage_ready_with("10.0.0.1:5555", &err).await.is_err());
        assert!(ensure_device_storage_ready_with("", &ready).await.is_err());
    }
}
