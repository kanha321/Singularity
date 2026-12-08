use std::sync::Arc;
use async_trait::async_trait;
use singularity_core::error::{CoreError, Result};
use singularity_core::host::HostInputPort;
use singularity_protocol::RemoteInputStatus;
use crate::input::InputManager;

pub struct DaemonInputAdapter {
    pub manager: Arc<InputManager>,
}

#[async_trait]
impl HostInputPort for DaemonInputAdapter {
    async fn set_enabled(&self, enabled: bool) -> Result<RemoteInputStatus> {
        self.manager.set_enabled(enabled).await.map_err(|e| CoreError::FeatureError {
            feature: "input",
            message: e.to_string(),
        })
    }

    async fn toggle(&self) -> Result<RemoteInputStatus> {
        self.manager.toggle().await.map_err(|e| CoreError::FeatureError {
            feature: "input",
            message: e.to_string(),
        })
    }

    async fn status(&self) -> RemoteInputStatus {
        self.manager.status().await
    }
}
