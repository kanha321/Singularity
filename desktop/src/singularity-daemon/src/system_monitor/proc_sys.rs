use std::fs;
use singularity_protocol::CoreCpuSample;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CpuJiffies {
    pub total: u64,
    pub idle: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CpuTickTotals {
    pub aggregate: CpuJiffies,
    pub per_core: Vec<CpuJiffies>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MemInfoStats {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
}

pub fn page_size_bytes() -> u64 {
    let ps = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if ps > 0 { ps as u64 } else { 4096 }
}

pub fn clock_ticks_per_sec() -> u64 {
    let clk = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if clk > 0 { clk as u64 } else { 100 }
}

pub fn parse_cpu_jiffies_line(fields: &str) -> Option<CpuJiffies> {
    let nums: Vec<u64> = fields.split_whitespace().filter_map(|s| s.parse().ok()).collect();
    if nums.len() < 4 {
        return None;
    }
    let idle = nums[3].saturating_add(nums.get(4).copied().unwrap_or(0));
    let total: u64 = nums.iter().take(8).sum();
    Some(CpuJiffies { total, idle })
}

pub fn parse_proc_stat(content: &str) -> CpuTickTotals {
    let mut aggregate = CpuJiffies::default();
    let mut per_core = Vec::new();
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("cpu ") {
            if let Some(j) = parse_cpu_jiffies_line(rest) { aggregate = j; }
        } else if let Some(rest) = line.strip_prefix("cpu") {
            let mut parts = rest.splitn(2, char::is_whitespace);
            if parts.next().is_some_and(|id| id.chars().all(|c| c.is_ascii_digit())) {
                if let Some(j) = parts.next().and_then(parse_cpu_jiffies_line) {
                    per_core.push(j);
                }
            }
        }
    }
    CpuTickTotals { aggregate, per_core }
}

/// Computes 0-100% CPU usage with wake-from-sleep zero-delta protection (htop/btop guard).
pub fn compute_cpu_percent(prev: &CpuJiffies, curr: &CpuJiffies) -> f32 {
    let delta_total = curr.total.saturating_sub(prev.total);
    if delta_total == 0 {
        return 0.0;
    }
    let delta_idle = curr.idle.saturating_sub(prev.idle).min(delta_total);
    let busy = delta_total.saturating_sub(delta_idle);
    ((busy as f64 / delta_total as f64) * 100.0).clamp(0.0, 100.0) as f32
}

pub fn compute_per_core_samples(prev: &[CpuJiffies], curr: &[CpuJiffies]) -> Vec<CoreCpuSample> {
    curr.iter().enumerate().map(|(idx, c)| {
        let usage = prev.get(idx).map(|p| compute_cpu_percent(p, c)).unwrap_or(0.0);
        CoreCpuSample { core_id: idx as u32, usage_percent: (usage * 10.0).round() / 10.0 }
    }).collect()
}

pub fn parse_proc_meminfo(content: &str) -> MemInfoStats {
    let (mut total_kb, mut free_kb, mut avail_kb, mut cached_kb) = (0u64, 0u64, None, 0u64);
    let (mut swap_total_kb, mut swap_free_kb) = (0u64, 0u64);
    for line in content.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else { continue };
        let val = parts.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        match key {
            "MemTotal:" => total_kb = val,
            "MemFree:" => free_kb = val,
            "MemAvailable:" => avail_kb = Some(val),
            "Cached:" => cached_kb = val,
            "SwapTotal:" => swap_total_kb = val,
            "SwapFree:" => swap_free_kb = val,
            _ => {}
        }
    }
    let avail_kb = avail_kb.unwrap_or_else(|| free_kb.saturating_add(cached_kb)).min(total_kb);
    MemInfoStats {
        total_bytes: total_kb << 10,
        available_bytes: avail_kb << 10,
        used_bytes: total_kb.saturating_sub(avail_kb) << 10,
        swap_total_bytes: swap_total_kb << 10,
        swap_used_bytes: swap_total_kb.saturating_sub(swap_free_kb.min(swap_total_kb)) << 10,
    }
}

pub fn read_system_ticks() -> CpuTickTotals {
    fs::read_to_string("/proc/stat").map(|s| parse_proc_stat(&s)).unwrap_or_default()
}

pub fn read_meminfo() -> MemInfoStats {
    fs::read_to_string("/proc/meminfo").map(|s| parse_proc_meminfo(&s)).unwrap_or_default()
}

pub fn read_uptime_secs() -> u64 {
    fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()))
        .map(|f| f.max(0.0) as u64)
        .unwrap_or(0)
}

pub fn read_hostname() -> String {
    fs::read_to_string("/proc/sys/kernel/hostname")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Linux Host".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_proc_stat_extracts_aggregate_and_per_core_jiffies() {
        let sample = "cpu  100 10 40 800 50 0 0 0\ncpu0 50 5 20 400 25 0 0 0\ncpu1 50 5 20 400 25 0 0 0\nintr 999\n";
        let totals = parse_proc_stat(sample);
        assert_eq!(totals.aggregate, CpuJiffies { total: 1000, idle: 850 });
        assert_eq!(totals.per_core.len(), 2);
        assert_eq!(totals.per_core[0], CpuJiffies { total: 500, idle: 425 });
    }

    #[test]
    fn compute_cpu_percent_handles_zero_delta_after_suspend() {
        let prev = CpuJiffies { total: 1000, idle: 800 };
        assert_eq!(compute_cpu_percent(&prev, &prev), 0.0);
        let curr = CpuJiffies { total: 1200, idle: 900 }; // busy = 100 / 200 = 50%
        assert!((compute_cpu_percent(&prev, &curr) - 50.0).abs() < 0.01);
    }

    #[test]
    fn parse_proc_meminfo_uses_mem_available_and_computes_swap() {
        let sample = "MemTotal:       16384000 kB\nMemFree:         1000000 kB\nMemAvailable:   10000000 kB\nSwapTotal:       4096000 kB\nSwapFree:        3096000 kB\n";
        let mem = parse_proc_meminfo(sample);
        assert_eq!(mem.total_bytes, 16384000 << 10);
        assert_eq!(mem.available_bytes, 10000000 << 10);
        assert_eq!(mem.used_bytes, 6384000 << 10);
        assert_eq!(mem.swap_used_bytes, 1000000 << 10);
    }
}
