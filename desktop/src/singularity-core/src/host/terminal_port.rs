use async_trait::async_trait;
use singularity_protocol::{CreateTerminalRequest, TerminalSessionSummary};
use crate::error::Result;

/// Host PTY terminal session manager abstraction isolating core from POSIX `openpty` and sockets.
#[async_trait]
pub trait HostTerminalPort: Send + Sync {
    async fn list_sessions(&self) -> Result<Vec<TerminalSessionSummary>> {
        Ok(Vec::new())
    }

    async fn create_session(&self, req: CreateTerminalRequest) -> Result<TerminalSessionSummary> {
        Ok(TerminalSessionSummary {
            id: "noop-1".into(),
            title: "sh".into(),
            shell: "/bin/sh".into(),
            cols: req.cols.unwrap_or(80),
            rows: req.rows.unwrap_or(24),
            clients: 0,
            exited: false,
            exit_code: None,
        })
    }

    async fn close_session(&self, _id: &str) -> Result<()> {
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct NoopTerminalPort;

impl HostTerminalPort for NoopTerminalPort {}
