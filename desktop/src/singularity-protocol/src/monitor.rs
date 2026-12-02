use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessSignal {
    Term,
    Kill,
    Stop,
    Cont,
}

impl ProcessSignal {
    pub fn as_libc(self) -> i32 {
        match self {
            Self::Term => 15,
            Self::Kill => 9,
            Self::Stop => 19,
            Self::Cont => 18,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CoreCpuSample {
    pub core_id: u32,
    pub usage_percent: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProcessSample {
    pub pid: u32,
    pub ppid: u32,
    pub name: String,
    pub cmdline: String,
    pub user: String,
    pub state: char,
    pub cpu_percent: f32,
    pub rss_bytes: u64,
    pub ram_percent: f32,
    pub threads: u32,
    pub nice: i32,
    pub is_kernel_thread: bool,
    pub uptime_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SystemMonitorSnapshot {
    pub timestamp_ms: u64,
    pub hostname: String,
    pub uptime_secs: u64,
    pub total_cpu_percent: f32,
    pub core_count: u32,
    pub cores: Vec<CoreCpuSample>,
    pub used_ram_bytes: u64,
    pub total_ram_bytes: u64,
    pub available_ram_bytes: u64,
    pub used_swap_bytes: u64,
    pub total_swap_bytes: u64,
    pub process_count: u32,
    pub processes: Vec<ProcessSample>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProcessDetail {
    pub pid: u32,
    pub parent_name: Option<String>,
    pub status_label: String,
    pub io_read_bytes: Option<u64>,
    pub io_write_bytes: Option<u64>,
    pub pss_bytes: Option<u64>,
    pub swap_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProcessSignalRequest {
    pub pid: u32,
    pub signal: ProcessSignal,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monitor_snapshot_roundtrip_preserves_fields() {
        let snap = SystemMonitorSnapshot {
            timestamp_ms: 1_700_000_000_000,
            hostname: "CelestialSepian".into(),
            uptime_secs: 3600,
            total_cpu_percent: 24.5,
            core_count: 16,
            cores: vec![CoreCpuSample { core_id: 0, usage_percent: 42.1 }],
            used_ram_bytes: 8_000_000_000,
            total_ram_bytes: 32_000_000_000,
            available_ram_bytes: 24_000_000_000,
            used_swap_bytes: 0,
            total_swap_bytes: 4_000_000_000,
            process_count: 1,
            processes: vec![ProcessSample {
                pid: 1088, ppid: 1, name: "singularity-daemon".into(),
                cmdline: "/usr/bin/singularity-daemon".into(), user: "kanhaji".into(),
                state: 'S', cpu_percent: 1.4, rss_bytes: 32_000_000, ram_percent: 0.1,
                threads: 12, nice: 0, is_kernel_thread: false, uptime_secs: 1200,
            }],
        };
        let encoded = serde_json::to_string(&snap).unwrap();
        let decoded: SystemMonitorSnapshot = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, snap);
    }

    #[test]
    fn process_signal_roundtrip_and_libc_numbers_match() {
        let req = ProcessSignalRequest { pid: 4242, signal: ProcessSignal::Term };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("\"term\""));
        let decoded: ProcessSignalRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, req);
        assert_eq!(ProcessSignal::Term.as_libc(), 15);
        assert_eq!(ProcessSignal::Kill.as_libc(), 9);
    }
}
