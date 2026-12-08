use singularity_protocol::{IpcRequest, IpcResponse, RemoteInputStatus};
use crate::client::SingularityClient;
use crate::error::{ClientError, Result};

impl SingularityClient {
    pub async fn set_remote_input(&self, enabled: bool) -> Result<RemoteInputStatus> {
        match self.send(&IpcRequest::SetRemoteInput { enabled }).await? {
            IpcResponse::RemoteInputStatus(s) => Ok(s),
            IpcResponse::Error(e) => Err(ClientError::DaemonError(e)),
            _ => Err(ClientError::DaemonError("Unexpected response for set remote input".into())),
        }
    }

    pub async fn toggle_remote_input(&self) -> Result<RemoteInputStatus> {
        match self.send(&IpcRequest::ToggleRemoteInput).await? {
            IpcResponse::RemoteInputStatus(s) => Ok(s),
            IpcResponse::Error(e) => Err(ClientError::DaemonError(e)),
            _ => Err(ClientError::DaemonError("Unexpected response for toggle remote input".into())),
        }
    }

    pub async fn get_remote_input_status(&self) -> Result<RemoteInputStatus> {
        match self.send(&IpcRequest::GetRemoteInputStatus).await? {
            IpcResponse::RemoteInputStatus(s) => Ok(s),
            IpcResponse::Error(e) => Err(ClientError::DaemonError(e)),
            _ => Err(ClientError::DaemonError("Unexpected response for remote input status".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_client_methods_instantiate() {
        let client = SingularityClient::new();
        assert!(client.socket_path.to_string_lossy().contains("singularity.sock"));
    }
}
