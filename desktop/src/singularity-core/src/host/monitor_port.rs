use async_trait::async_trait;
use tokio::sync::mpsc;
use singularity_protocol::{ProcessDetail, ProcessSignal, SystemMonitorSnapshot};
use crate::error::Result;

/// Host Linux process and resource monitoring port (procfs / signal dispatch).
#[async_trait]
pub trait HostMonitorPort: Send + Sync {
    async fn sample_snapshot(&self) -> Result<SystemMonitorSnapshot> {
        Ok(empty_snapshot())
    }

    async fn process_detail(&self, pid: u32) -> Result<ProcessDetail> {
        Ok(ProcessDetail {
            pid,
            parent_name: None,
            status_label: "Unknown".into(),
            io_read_bytes: None,
            io_write_bytes: None,
            pss_bytes: None,
            swap_bytes: None,
        })
    }

    async fn signal_process(&self, _pid: u32, _signal: ProcessSignal) -> Result<()> {
        Ok(())
    }

    async fn subscribe_snapshots(&self, _interval_ms: u64) -> Result<mpsc::Receiver<SystemMonitorSnapshot>> {
        let (_tx, rx) = mpsc::channel(1);
        Ok(rx)
    }
}

/// Default no-op monitor port for isolated unit tests.
#[derive(Debug, Default)]
pub struct NoopMonitorPort;

impl HostMonitorPort for NoopMonitorPort {}

fn empty_snapshot() -> SystemMonitorSnapshot {
    SystemMonitorSnapshot {
        timestamp_ms: 0,
        hostname: String::new(),
        uptime_secs: 0,
        total_cpu_percent: 0.0,
        core_count: 0,
        cores: Vec::new(),
        used_ram_bytes: 0,
        total_ram_bytes: 0,
        available_ram_bytes: 0,
        used_swap_bytes: 0,
        total_swap_bytes: 0,
        process_count: 0,
        processes: Vec::new(),
    }
}
