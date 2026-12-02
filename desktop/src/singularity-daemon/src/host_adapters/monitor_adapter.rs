use async_trait::async_trait;
use tokio::sync::mpsc;
use singularity_core::error::{CoreError, Result};
use singularity_core::host::HostMonitorPort;
use singularity_protocol::{ProcessDetail, ProcessSignal, SystemMonitorSnapshot};
use crate::system_monitor::{proc_detail, send_process_signal, MonitorSampler};

pub struct DaemonMonitorAdapter {
    pub sampler: MonitorSampler,
}

#[async_trait]
impl HostMonitorPort for DaemonMonitorAdapter {
    async fn sample_snapshot(&self) -> Result<SystemMonitorSnapshot> {
        Ok(self.sampler.sample_once().await)
    }

    async fn process_detail(&self, pid: u32) -> Result<ProcessDetail> {
        tokio::task::spawn_blocking(move || proc_detail::collect_process_detail(pid))
            .await
            .map_err(|e| CoreError::FeatureError { feature: "monitor", message: e.to_string() })?
            .map_err(|e| CoreError::FeatureError { feature: "monitor", message: e.to_string() })
    }

    async fn signal_process(&self, pid: u32, signal: ProcessSignal) -> Result<()> {
        send_process_signal(pid, signal)
            .map_err(|e| CoreError::FeatureError { feature: "monitor", message: e.to_string() })
    }

    async fn subscribe_snapshots(&self, interval_ms: u64) -> Result<mpsc::Receiver<SystemMonitorSnapshot>> {
        Ok(self.sampler.subscribe(interval_ms).await)
    }
}
