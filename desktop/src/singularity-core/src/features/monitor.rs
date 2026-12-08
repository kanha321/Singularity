use async_trait::async_trait;
use singularity_protocol::ProcessSignalRequest;
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::event::DeviceEvent;
use crate::feature::{
    CommandResponse, Feature, FeatureCommand, FeatureContext, FeatureRequirements, FeatureState,
    FeatureStatus, PauseReason, RequirementLevel,
};
use crate::host::HostBridge;

/// Pluggable host system and process monitor feature isolated behind HostMonitorPort.
#[derive(Default)]
pub struct MonitorFeature {
    connected: bool,
}

impl MonitorFeature {
    pub fn new() -> Self { Self { connected: false } }
}

#[async_trait]
impl Feature for MonitorFeature {
    fn id(&self) -> &'static str { "monitor" }
    fn name(&self) -> &'static str { "System Monitor" }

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
            "snapshot" => {
                let snap = ctx.host.monitor().sample_snapshot().await?;
                Ok(CommandResponse::Ok(serde_json::to_value(snap)?))
            }
            "detail" => {
                let Some(pid) = cmd.payload.get("pid").and_then(|v| v.as_u64()).map(|p| p as u32) else {
                    return Ok(CommandResponse::Err("Missing pid field".into()));
                };
                let detail = ctx.host.monitor().process_detail(pid).await?;
                Ok(CommandResponse::Ok(serde_json::to_value(detail)?))
            }
            "signal" => {
                let req: ProcessSignalRequest = serde_json::from_value(cmd.payload.clone())?;
                ctx.host.monitor().signal_process(req.pid, req.signal).await?;
                Ok(CommandResponse::Ok(serde_json::json!({ "ok": true, "pid": req.pid })))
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
    use singularity_protocol::ProcessSignal;
    use crate::host::HostMonitorPort;

    struct FakeMonitor {
        signals: Mutex<Vec<(u32, ProcessSignal)>>,
    }

    #[async_trait]
    impl HostMonitorPort for FakeMonitor {
        async fn signal_process(&self, pid: u32, signal: ProcessSignal) -> Result<()> {
            self.signals.lock().await.push((pid, signal));
            Ok(())
        }
    }

    #[tokio::test]
    async fn monitor_feature_dispatches_snapshot_and_signal_through_port() {
        let mut feature = MonitorFeature::new();
        let port = Arc::new(FakeMonitor { signals: Mutex::new(Vec::new()) });
        let host = HostBridge::noop().with_monitor(port.clone());
        let ctx = FeatureContext::new(None, &host);

        let snap_res = feature.on_command(&FeatureCommand {
            target_feature: "monitor".into(), action: "snapshot".into(), payload: serde_json::Value::Null,
        }, &ctx).await.unwrap();
        assert!(matches!(snap_res, CommandResponse::Ok(_)));

        let sig_res = feature.on_command(&FeatureCommand {
            target_feature: "monitor".into(),
            action: "signal".into(),
            payload: serde_json::json!({ "pid": 4321, "signal": "term" }),
        }, &ctx).await.unwrap();
        assert!(matches!(sig_res, CommandResponse::Ok(_)));
        assert_eq!(port.signals.lock().await.as_slice(), &[(4321, ProcessSignal::Term)]);
    }
}
