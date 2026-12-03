use std::sync::Arc;
use async_trait::async_trait;
use singularity_core::host::HostTerminalPort;
use singularity_core::{CoreError, Result};
use singularity_protocol::{CreateTerminalRequest, TerminalSessionSummary};
use crate::terminal::TerminalManager;

/// Adapts Daemon's POSIX PTY TerminalManager cleanly behind `singularity-core`'s HostTerminalPort.
pub struct DaemonTerminalAdapter {
    pub manager: Arc<TerminalManager>,
}

#[async_trait]
impl HostTerminalPort for DaemonTerminalAdapter {
    async fn list_sessions(&self) -> Result<Vec<TerminalSessionSummary>> {
        Ok(self.manager.list_sessions().await)
    }

    async fn create_session(&self, req: CreateTerminalRequest) -> Result<TerminalSessionSummary> {
        self.manager
            .create_session(req)
            .await
            .map_err(|e| CoreError::FeatureError { feature: "terminal", message: e.to_string() })
    }

    async fn close_session(&self, id: &str) -> Result<()> {
        if self.manager.close_session(id).await {
            Ok(())
        } else {
            Err(CoreError::FeatureError { feature: "terminal", message: format!("Unknown session: {id}") })
        }
    }
}
