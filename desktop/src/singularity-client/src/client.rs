use std::path::{Path, PathBuf};
use tokio::net::UnixStream;
use singularity_protocol::constants::default_ipc_socket_path;
use singularity_protocol::{FeatureStatus, IpcRequest, IpcResponse};
use crate::error::{ClientError, Result};
use crate::framed::{read_framed, write_framed};

/// Result of a biometric authentication request including rejection diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthOutcome {
    pub success: bool,
    pub reason: Option<String>,
    pub failed_attempts: u32,
}

pub struct SingularityClient {
    pub(crate) socket_path: PathBuf,
}

impl SingularityClient {
    pub fn new() -> Self { Self { socket_path: default_ipc_socket_path() } }

    pub fn with_socket_path<P: AsRef<Path>>(path: P) -> Self {
        Self { socket_path: path.as_ref().to_path_buf() }
    }

    async fn connect(&self) -> Result<UnixStream> {
        UnixStream::connect(&self.socket_path).await
            .map_err(|e| ClientError::ConnectionFailed(self.socket_path.display().to_string(), e))
    }

    pub async fn send(&self, request: &IpcRequest) -> Result<IpcResponse> {
        let mut stream = self.connect().await?;
        write_framed(&mut stream, request).await?;
        read_framed(&mut stream).await
    }

    async fn send_expect_ok(&self, request: &IpcRequest) -> Result<()> {
        match self.send(request).await? {
            IpcResponse::Ok => Ok(()),
            IpcResponse::Error(e) => Err(ClientError::DaemonError(e)),
            _ => Err(ClientError::DaemonError("Unexpected response".into())),
        }
    }

    pub async fn get_status(&self) -> Result<Vec<FeatureStatus>> {
        match self.send(&IpcRequest::GetStatus).await? {
            IpcResponse::Status(s) => Ok(s),
            IpcResponse::Error(e) => Err(ClientError::DaemonError(e)),
            _ => Err(ClientError::DaemonError("Unexpected response".into())),
        }
    }

    pub async fn set_clipboard(&self, text: &str) -> Result<()> {
        self.send_expect_ok(&IpcRequest::SetClipboard { text: text.into() }).await
    }

    pub async fn accept_call(&self) -> Result<()> { self.send_expect_ok(&IpcRequest::AcceptCall).await }
    pub async fn end_call(&self) -> Result<()> { self.send_expect_ok(&IpcRequest::EndCall).await }
    pub async fn cancel_biometric(&self) -> Result<()> { self.send_expect_ok(&IpcRequest::CancelBiometric).await }
    pub async fn open_url(&self, url: &str) -> Result<()> {
        self.send_expect_ok(&IpcRequest::OpenUrl { url: url.into() }).await
    }

    pub async fn mount_storage(&self, remote_path: Option<String>) -> Result<String> {
        match self.send(&IpcRequest::MountStorage { remote_path }).await? {
            IpcResponse::StorageMounted { mount_point } => Ok(mount_point),
            IpcResponse::Error(e) => Err(ClientError::DaemonError(e)),
            _ => Err(ClientError::DaemonError("Unexpected response".into())),
        }
    }

    pub async fn unmount_storage(&self) -> Result<()> {
        match self.send(&IpcRequest::UnmountStorage).await? {
            IpcResponse::StorageUnmounted | IpcResponse::Ok => Ok(()),
            IpcResponse::Error(e) => Err(ClientError::DaemonError(e)),
            _ => Err(ClientError::DaemonError("Unexpected response".into())),
        }
    }

    pub async fn authenticate_biometric_outcome<F>(
        &self,
        reason: &str,
        timeout_secs: u32,
        mut on_progress: F,
    ) -> Result<AuthOutcome>
    where
        F: FnMut(singularity_protocol::AuthProgressEvent),
    {
        let mut stream = self.connect().await?;
        let req = IpcRequest::AuthenticateBiometric { reason: reason.to_string(), timeout_secs };
        write_framed(&mut stream, &req).await?;

        loop {
            match read_framed(&mut stream).await? {
                IpcResponse::AuthProgress(event) => on_progress(event),
                IpcResponse::AuthResult { success, reason, failed_attempts } => {
                    return Ok(AuthOutcome { success, reason, failed_attempts });
                }
                IpcResponse::Error(msg) => return Err(ClientError::DaemonError(msg)),
                _ => return Err(ClientError::DaemonError("Unexpected auth response".into())),
            }
        }
    }

    pub async fn authenticate_biometric_streaming<F>(
        &self,
        reason: &str,
        timeout_secs: u32,
        on_progress: F,
    ) -> Result<bool>
    where
        F: FnMut(singularity_protocol::AuthProgressEvent),
    {
        self.authenticate_biometric_outcome(reason, timeout_secs, on_progress).await.map(|o| o.success)
    }

    pub async fn authenticate_biometric(&self, reason: &str, timeout_secs: u32) -> Result<bool> {
        self.authenticate_biometric_streaming(reason, timeout_secs, |_| {}).await
    }

    pub async fn remount_system(&self, rw: bool) -> Result<String> {
        match self.send(&IpcRequest::RemountSystem { read_write: rw }).await? {
            IpcResponse::Custom(val) => Ok(val.as_str().unwrap_or("").to_string()),
            IpcResponse::Ok => Ok(if rw { "read-write (rw)" } else { "read-only (ro)" }.into()),
            IpcResponse::Error(e) => Err(ClientError::DaemonError(e)),
            _ => Err(ClientError::DaemonError("Unexpected response".into())),
        }
    }

    pub async fn feature_command(&self, feature: &str, action: &str, payload: serde_json::Value) -> Result<serde_json::Value> {
        let req = IpcRequest::Custom { feature: feature.into(), action: action.into(), payload };
        match self.send(&req).await? {
            IpcResponse::Custom(val) => Ok(val),
            IpcResponse::Ok => Ok(serde_json::Value::Null),
            IpcResponse::Error(e) => Err(ClientError::DaemonError(e)),
            _ => Err(ClientError::DaemonError("Unexpected response".into())),
        }
    }
}

impl Default for SingularityClient {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::UnixListener;

    #[test]
    fn default_client_resolves_run_user_socket_path() {
        let client = SingularityClient::new();
        assert!(client.socket_path.to_str().unwrap().contains("singularity.sock"));
    }

    async fn write_test_resp(stream: &mut UnixStream, resp: &IpcResponse) {
        use tokio::io::AsyncWriteExt;
        let bytes = serde_json::to_vec(resp).unwrap();
        stream.write_all(&(bytes.len() as u32).to_be_bytes()).await.unwrap();
        stream.write_all(&bytes).await.unwrap();
    }

    #[tokio::test]
    async fn authenticate_biometric_outcome_preserves_failure_reason() {
        use tokio::io::AsyncReadExt;
        let sock_path = std::env::temp_dir().join(format!("singularity_client_auth_{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&sock_path);
        let listener = UnixListener::bind(&sock_path).unwrap();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut len_buf = [0u8; 4];
            stream.read_exact(&mut len_buf).await.unwrap();
            let mut body = vec![0u8; u32::from_be_bytes(len_buf) as usize];
            stream.read_exact(&mut body).await.unwrap();
            let _: IpcRequest = serde_json::from_slice(&body).unwrap();
            write_test_resp(&mut stream, &IpcResponse::AuthProgress(singularity_protocol::AuthProgressEvent::Ready {
                device_name: Some("POCO F5".into()),
            })).await;
            write_test_resp(&mut stream, &IpcResponse::AuthResult {
                success: false,
                reason: Some("Counter 7 <= last_counter 29".into()),
                failed_attempts: 1,
            }).await;
        });

        let client = SingularityClient::with_socket_path(&sock_path);
        let mut events = Vec::new();
        let outcome = client.authenticate_biometric_outcome("sudo", 10, |ev| events.push(ev)).await.unwrap();
        server.await.unwrap();
        let _ = std::fs::remove_file(&sock_path);

        assert!(!outcome.success);
        assert_eq!(outcome.reason.as_deref(), Some("Counter 7 <= last_counter 29"));
        assert_eq!(outcome.failed_attempts, 1);
        assert_eq!(events.len(), 1);
    }
}
