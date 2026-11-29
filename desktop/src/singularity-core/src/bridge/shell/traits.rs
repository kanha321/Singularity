use async_trait::async_trait;
use crate::error::Result;

/// Execution boundary for UID 2000 Android shell commands.
#[async_trait]
pub trait ShellCommandRunner: Send + Sync {
    async fn exec_command(&self, command: &str) -> Result<String>;
}

/// Optional sink for pushing clipboard text directly onto the device clipboard highway.
#[async_trait]
pub trait ShellClipboardSink: Send + Sync {
    async fn push_clipboard(&self, text: &str) -> Result<()>;
}
