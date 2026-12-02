use std::fs;
use std::path::PathBuf;
use singularity_protocol::ProcessDetail;
use crate::system_monitor::proc_pid::parse_proc_stat_line;

pub fn human_state_label(state: char) -> &'static str {
    match state {
        'R' => "Running",
        'S' => "Sleeping (Interruptible)",
        'D' => "Disk Sleep (Uninterruptible)",
        'Z' => "Zombie",
        'T' => "Stopped (Signal)",
        't' => "Tracing Stop",
        'I' => "Idle Kernel Thread",
        'X' => "Dead",
        _ => "Unknown",
    }
}

pub fn parse_proc_io(content: &str) -> (Option<u64>, Option<u64>) {
    let (mut read_b, mut write_b) = (None, None);
    for line in content.lines() {
        if let Some(val) = line.strip_prefix("read_bytes:") {
            read_b = val.trim().parse().ok();
        } else if let Some(val) = line.strip_prefix("write_bytes:") {
            write_b = val.trim().parse().ok();
        }
    }
    (read_b, write_b)
}

pub fn parse_smaps_rollup_kb(content: &str) -> (Option<u64>, Option<u64>) {
    let (mut pss_bytes, mut swap_bytes) = (None, None);
    for line in content.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else { continue };
        let val_kb = parts.next().and_then(|v| v.parse::<u64>().ok());
        match key {
            "Pss:" => pss_bytes = val_kb.map(|k| k << 10),
            "Swap:" => swap_bytes = val_kb.map(|k| k << 10),
            _ => {}
        }
    }
    (pss_bytes, swap_bytes)
}

/// Collects expensive per-PID metrics (`io`, `smaps_rollup`) on demand only for one selected process.
pub fn collect_process_detail(pid: u32) -> std::io::Result<ProcessDetail> {
    let proc_dir = PathBuf::from("/proc").join(pid.to_string());
    let stat_raw = fs::read_to_string(proc_dir.join("stat"))?;
    let (_, st) = parse_proc_stat_line(&stat_raw)
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid stat"))?;
    let parent_name = fs::read_to_string(format!("/proc/{}/comm", st.ppid))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let (io_read_bytes, io_write_bytes) = fs::read_to_string(proc_dir.join("io"))
        .ok()
        .map(|s| parse_proc_io(&s))
        .unwrap_or((None, None));
    let (pss_bytes, swap_bytes) = fs::read_to_string(proc_dir.join("smaps_rollup"))
        .ok()
        .map(|s| parse_smaps_rollup_kb(&s))
        .unwrap_or((None, None));

    Ok(ProcessDetail {
        pid,
        parent_name,
        status_label: human_state_label(st.state).to_string(),
        io_read_bytes,
        io_write_bytes,
        pss_bytes,
        swap_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_proc_io_and_smaps_rollup_extracts_byte_counts() {
        let io = "rchar: 100\nwchar: 200\nread_bytes: 4096\nwrite_bytes: 8192\n";
        assert_eq!(parse_proc_io(io), (Some(4096), Some(8192)));

        let smaps = "Rss: 2048 kB\nPss: 1024 kB\nSwap: 512 kB\n";
        assert_eq!(parse_smaps_rollup_kb(smaps), (Some(1024 << 10), Some(512 << 10)));
        assert_eq!(human_state_label('R'), "Running");
    }
}
