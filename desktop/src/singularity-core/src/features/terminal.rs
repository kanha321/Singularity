use async_trait::async_trait;
use singularity_protocol::CreateTerminalRequest;
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::event::DeviceEvent;
use crate::feature::{
    CommandResponse, Feature, FeatureCommand, FeatureContext, FeatureRequirements, FeatureState,
    FeatureStatus, PauseReason, RequirementLevel,
};
use crate::host::HostBridge;

/// Pluggable remote PC PTY terminal feature isolated behind HostTerminalPort.
#[derive(Default)]
pub struct TerminalFeature {
    connected: bool,
}

impl TerminalFeature {
    pub fn new() -> Self { Self { connected: false } }
}

#[async_trait]
impl Feature for TerminalFeature {
    fn id(&self) -> &'static str { "terminal" }
    fn name(&self) -> &'static str { "PC Terminal" }

    fn requirements(&self) -> FeatureRequirements {
        FeatureRequirements {
            root: RequirementLevel::Optional,
            shell: RequirementLevel::Optional,
            app: RequirementLevel::Optional,
        }
    }

    fn status(&self) -> FeatureStatus {
        let state = if self.connected { FeatureState::Active } else { FeatureState::Inactive };
        FeatureStatus { id: self.id().into(), name: self.name().into(), state }
    }

    async fn on_connected(&mut self, _device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        self.connected = true;
        Ok(())
    }

    async fn on_paused(&mut self, reason: PauseReason, _host: &HostBridge) -> Result<()> {
        if reason == PauseReason::TransientLinkLoss { self.connected = false; }
        Ok(())
    }

    async fn on_resumed(&mut self, _device: &DeviceBridge, _host: &HostBridge) -> Result<()> {
        self.connected = true;
        Ok(())
    }

    async fn on_disconnected(&mut self, _host: &HostBridge) -> Result<()> {
        self.connected = false;
        Ok(())
    }

    async fn on_event(&mut self, _event: &DeviceEvent, _ctx: &FeatureContext<'_>) -> Result<()> { Ok(()) }

    async fn on_command(&mut self, cmd: &FeatureCommand, ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
        match cmd.action.as_str() {
            "list" => {
                let sessions = ctx.host.terminal().list_sessions().await?;
                Ok(CommandResponse::Ok(serde_json::to_value(sessions)?))
            }
            "create" => {
                let req: CreateTerminalRequest = serde_json::from_value(cmd.payload.clone()).unwrap_or_default();
                let created = ctx.host.terminal().create_session(req).await?;
                Ok(CommandResponse::Ok(serde_json::to_value(created)?))
            }
            "close" => {
                let Some(id) = cmd.payload.get("id").and_then(|v| v.as_str()) else {
                    return Ok(CommandResponse::Err("Missing session id".into()));
                };
                ctx.host.terminal().close_session(id).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "ok": true, "id": id })))
            }
            _ => Ok(CommandResponse::Unsupported),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::sync::Mutex;
    use singularity_protocol::TerminalSessionSummary;
    use crate::host::HostTerminalPort;

    struct FakeTerminalPort {
        closed: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl HostTerminalPort for FakeTerminalPort {
        async fn create_session(&self, req: CreateTerminalRequest) -> Result<TerminalSessionSummary> {
            Ok(TerminalSessionSummary {
                id: "term-7".into(),
                title: "zsh".into(),
                shell: "/bin/zsh".into(),
                cols: req.cols.unwrap_or(100),
                rows: req.rows.unwrap_or(30),
                clients: 0,
                exited: false,
                exit_code: None,
            })
        }

        async fn close_session(&self, id: &str) -> Result<()> {
            self.closed.lock().await.push(id.to_string());
            Ok(())
        }
    }

    #[tokio::test]
    async fn terminal_feature_dispatches_session_commands_through_port() {
        let port = Arc::new(FakeTerminalPort { closed: Mutex::new(Vec::new()) });
        let host = HostBridge::noop().with_terminal(port.clone());
        let ctx = FeatureContext::new(None, &host);
        let mut feat = TerminalFeature::new();

        let created = feat.on_command(
            &FeatureCommand {
                target_feature: "terminal".into(),
                action: "create".into(),
                payload: serde_json::json!({ "cols": 110, "rows": 40 }),
            },
            &ctx,
        ).await.unwrap();
        assert!(matches!(created, CommandResponse::Ok(v) if v["cols"] == 110 && v["id"] == "term-7"));

        let closed = feat.on_command(
            &FeatureCommand {
                target_feature: "terminal".into(),
                action: "close".into(),
                payload: serde_json::json!({ "id": "term-7" }),
            },
            &ctx,
        ).await.unwrap();
        assert!(matches!(closed, CommandResponse::Ok(v) if v["ok"] == true));
        assert_eq!(port.closed.lock().await.as_slice(), &["term-7"]);
    }
}
