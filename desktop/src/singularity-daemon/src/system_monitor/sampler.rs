use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::{mpsc, Mutex};
use singularity_protocol::{ProcessSignal, SystemMonitorSnapshot};
use crate::system_monitor::proc_pid::ProcCollectorCache;
use crate::system_monitor::proc_sys::{
    compute_cpu_percent, compute_per_core_samples, read_hostname, read_meminfo, read_system_ticks,
    read_uptime_secs, CpuTickTotals,
};

struct CollectorEngine {
    hostname: String,
    prev_ticks: Option<CpuTickTotals>,
    proc_cache: ProcCollectorCache,
}

impl CollectorEngine {
    fn new() -> Self {
        Self { hostname: read_hostname(), prev_ticks: None, proc_cache: ProcCollectorCache::default() }
    }

    fn collect_next(&mut self) -> SystemMonitorSnapshot {
        let curr_ticks = read_system_ticks();
        let mem = read_meminfo();
        let uptime_secs = read_uptime_secs();
        let (total_cpu_percent, total_delta, cores) = match &self.prev_ticks {
            Some(prev) => (
                (compute_cpu_percent(&prev.aggregate, &curr_ticks.aggregate) * 10.0).round() / 10.0,
                curr_ticks.aggregate.total.saturating_sub(prev.aggregate.total),
                compute_per_core_samples(&prev.per_core, &curr_ticks.per_core),
            ),
            None => (0.0, 0, compute_per_core_samples(&[], &curr_ticks.per_core)),
        };
        let processes = self.proc_cache.collect_all(total_delta, mem.total_bytes, uptime_secs);
        self.prev_ticks = Some(curr_ticks);

        let timestamp_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        SystemMonitorSnapshot {
            timestamp_ms,
            hostname: self.hostname.clone(),
            uptime_secs,
            total_cpu_percent,
            core_count: cores.len().max(1) as u32,
            cores,
            used_ram_bytes: mem.used_bytes,
            total_ram_bytes: mem.total_bytes,
            available_ram_bytes: mem.available_bytes,
            used_swap_bytes: mem.swap_used_bytes,
            total_swap_bytes: mem.swap_total_bytes,
            process_count: processes.len() as u32,
            processes,
        }
    }
}

/// On-demand 1Hz procfs sampler active only while at least one stream subscriber is open.
#[derive(Clone)]
pub struct MonitorSampler {
    subscribers: Arc<Mutex<Vec<mpsc::Sender<SystemMonitorSnapshot>>>>,
    running: Arc<Mutex<bool>>,
    adhoc_engine: Arc<StdMutex<CollectorEngine>>,
}

impl Default for MonitorSampler {
    fn default() -> Self { Self::new() }
}

impl MonitorSampler {
    pub fn new() -> Self {
        Self {
            subscribers: Arc::new(Mutex::new(Vec::new())),
            running: Arc::new(Mutex::new(false)),
            adhoc_engine: Arc::new(StdMutex::new(CollectorEngine::new())),
        }
    }

    pub async fn sample_once(&self) -> SystemMonitorSnapshot {
        let eng = Arc::clone(&self.adhoc_engine);
        tokio::task::spawn_blocking(move || {
            let mut guard = eng.lock().unwrap_or_else(|e| e.into_inner());
            if guard.prev_ticks.is_none() {
                let _ = guard.collect_next();
                std::thread::sleep(Duration::from_millis(120));
            }
            guard.collect_next()
        }).await.unwrap_or_else(|_| CollectorEngine::new().collect_next())
    }

    pub async fn subscribe(&self, interval_ms: u64) -> mpsc::Receiver<SystemMonitorSnapshot> {
        let (tx, rx) = mpsc::channel(4);
        {
            let mut subs = self.subscribers.lock().await;
            subs.retain(|s| !s.is_closed());
            subs.push(tx);
        }
        let mut is_running = self.running.lock().await;
        if !*is_running {
            *is_running = true;
            let subs_ref = Arc::clone(&self.subscribers);
            let running_ref = Arc::clone(&self.running);
            let period = Duration::from_millis(interval_ms.clamp(500, 5000));
            tokio::spawn(async move { run_sampler_loop(subs_ref, running_ref, period).await; });
        }
        rx
    }
}

async fn run_sampler_loop(
    subscribers: Arc<Mutex<Vec<mpsc::Sender<SystemMonitorSnapshot>>>>,
    running: Arc<Mutex<bool>>,
    period: Duration,
) {
    let engine = Arc::new(StdMutex::new(CollectorEngine::new()));
    let eng_warm = Arc::clone(&engine);
    let _ = tokio::task::spawn_blocking(move || eng_warm.lock().unwrap_or_else(|e| e.into_inner()).collect_next()).await;
    tokio::time::sleep(Duration::from_millis(200)).await;

    loop {
        let eng_tick = Arc::clone(&engine);
        let Ok(snap) = tokio::task::spawn_blocking(move || eng_tick.lock().unwrap_or_else(|e| e.into_inner()).collect_next()).await else {
            break;
        };
        let mut subs = subscribers.lock().await;
        subs.retain(|s| !s.is_closed());
        for s in subs.iter() { let _ = s.try_send(snap.clone()); }
        if subs.is_empty() {
            *running.lock().await = false;
            return;
        }
        drop(subs);
        tokio::time::sleep(period).await;
    }
    *running.lock().await = false;
}

pub fn send_process_signal(pid: u32, signal: ProcessSignal) -> std::io::Result<()> {
    if pid <= 1 {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "Refusing to signal kernel init/PID<=1"));
    }
    let rc = unsafe { libc::kill(pid as libc::pid_t, signal.as_libc()) };
    if rc == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn send_process_signal_rejects_pid_one_and_zero() {
        assert!(send_process_signal(0, ProcessSignal::Term).is_err());
        assert!(send_process_signal(1, ProcessSignal::Kill).is_err());
    }

    #[tokio::test]
    async fn collector_engine_produces_valid_host_snapshot() {
        let sampler = MonitorSampler::new();
        let snap = sampler.sample_once().await;
        assert!(snap.total_ram_bytes > 0);
        assert!(snap.core_count >= 1);
        assert!(!snap.processes.is_empty());
    }
}
