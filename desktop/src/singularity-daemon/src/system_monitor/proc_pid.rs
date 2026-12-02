use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use singularity_protocol::ProcessSample;
use crate::system_monitor::proc_sys::{clock_ticks_per_sec, page_size_bytes};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatFields {
    pub state: char,
    pub ppid: u32,
    pub utime: u64,
    pub stime: u64,
    pub nice: i32,
    pub threads: u32,
    pub starttime: u64,
    pub rss_pages: u64,
}

#[derive(Debug, Clone)]
struct CachedMeta {
    starttime: u64,
    name: String,
    cmdline: String,
    user: String,
}

#[derive(Default)]
pub struct ProcCollectorCache {
    meta: HashMap<u32, CachedMeta>,
    prev_ticks: HashMap<u32, (u64, u64)>,
    uid_names: HashMap<u32, String>,
}

/// Parses `/proc/<pid>/stat` safely by splitting after the last `)` (handles spaces & nested parens).
pub fn parse_proc_stat_line(content: &str) -> Option<(String, StatFields)> {
    let open = content.find('(')?;
    let close = content.rfind(')')?;
    if close <= open { return None; }
    let comm = content[open + 1..close].to_string();
    let rest: Vec<&str> = content.get(close + 1..)?.split_whitespace().collect();
    if rest.len() <= 21 { return None; }
    let state = rest[0].chars().next().unwrap_or('?');
    let ppid = rest[1].parse().ok()?;
    let utime = rest[11].parse().ok()?;
    let stime = rest[12].parse().ok()?;
    let nice = rest[16].parse().ok()?;
    let threads = rest[17].parse().ok()?;
    let starttime = rest[19].parse().ok()?;
    let rss_pages = rest[21].parse().ok()?;
    Some((comm, StatFields { state, ppid, utime, stime, nice, threads, starttime, rss_pages }))
}

pub fn format_cmdline_compact(bytes: &[u8]) -> String {
    let full = crate::process::format_cmdline_bytes(bytes);
    if full.chars().count() <= 256 { full } else { format!("{}...", full.chars().take(253).collect::<String>()) }
}

pub fn resolve_display_name(comm: &str, cmdline: &str) -> String {
    if comm.len() >= 15 {
        if let Some(exe_name) = cmdline.split_whitespace().next().and_then(|s| Path::new(s).file_name()).and_then(|n| n.to_str()) {
            if exe_name.starts_with(comm) { return exe_name.to_string(); }
        }
    }
    comm.to_string()
}

pub fn parse_status_uid(status_str: &str) -> Option<u32> {
    status_str.lines().find_map(|line| {
        line.strip_prefix("Uid:")?.split_whitespace().next()?.parse().ok()
    })
}

fn lookup_username(uid: u32, cache: &mut HashMap<u32, String>) -> String {
    if let Some(name) = cache.get(&uid) { return name.clone(); }
    let resolved = unsafe {
        let pw = libc::getpwuid(uid as libc::uid_t);
        if !pw.is_null() && !(*pw).pw_name.is_null() {
            std::ffi::CStr::from_ptr((*pw).pw_name).to_string_lossy().into_owned()
        } else { uid.to_string() }
    };
    cache.insert(uid, resolved.clone());
    resolved
}

fn read_statm_rss_pages(proc_dir: &Path) -> Option<u64> {
    let raw = fs::read_to_string(proc_dir.join("statm")).ok()?;
    raw.split_whitespace().nth(1)?.parse().ok()
}

impl ProcCollectorCache {
    pub fn collect_all(&mut self, total_cpu_delta: u64, total_ram_bytes: u64, sys_uptime_secs: u64) -> Vec<ProcessSample> {
        let Ok(entries) = fs::read_dir("/proc") else { return Vec::new(); };
        let page_sz = page_size_bytes();
        let clk_tck = clock_ticks_per_sec().max(1);
        let mut seen = HashSet::new();
        let mut results = Vec::with_capacity(256);

        for entry in entries.flatten() {
            let fname = entry.file_name();
            let Some(pid) = fname.to_str().and_then(|s| s.parse::<u32>().ok()).filter(|&p| p > 0) else { continue };
            let proc_dir = entry.path();
            let Ok(stat_raw) = fs::read_to_string(proc_dir.join("stat")) else { continue };
            let Some((comm, st)) = parse_proc_stat_line(&stat_raw) else { continue };
            seen.insert(pid);

            let meta_valid = self.meta.get(&pid).is_some_and(|m| m.starttime == st.starttime);
            if !meta_valid {
                let cmdline = fs::read(proc_dir.join("cmdline")).map(|b| format_cmdline_compact(&b)).unwrap_or_default();
                let name = resolve_display_name(&comm, &cmdline);
                let uid = fs::read_to_string(proc_dir.join("status")).ok().and_then(|s| parse_status_uid(&s)).unwrap_or(0);
                let user = lookup_username(uid, &mut self.uid_names);
                self.meta.insert(pid, CachedMeta { starttime: st.starttime, name, cmdline, user });
            }
            let meta = &self.meta[&pid];

            let mut rss_bytes = st.rss_pages.saturating_mul(page_sz);
            if total_ram_bytes > 0 && rss_bytes >= total_ram_bytes {
                if let Some(pages) = read_statm_rss_pages(&proc_dir) {
                    rss_bytes = pages.saturating_mul(page_sz).min(total_ram_bytes);
                }
            }
            let proc_ticks = st.utime.saturating_add(st.stime);
            let cpu_percent = match self.prev_ticks.get(&pid) {
                Some(&(prev_start, prev_t)) if prev_start == st.starttime && total_cpu_delta > 0 => {
                    let dp = proc_ticks.saturating_sub(prev_t);
                    (((dp as f64 / total_cpu_delta as f64) * 100.0).clamp(0.0, 100.0) * 10.0).round() as f32 / 10.0
                }
                _ => 0.0,
            };
            self.prev_ticks.insert(pid, (st.starttime, proc_ticks));

            let ram_percent = if total_ram_bytes > 0 {
                ((rss_bytes as f64 / total_ram_bytes as f64) * 100.0 * 10.0).round() as f32 / 10.0
            } else { 0.0 };
            let uptime_secs = sys_uptime_secs.saturating_sub(st.starttime / clk_tck);
            results.push(ProcessSample {
                pid, ppid: st.ppid, name: meta.name.clone(), cmdline: meta.cmdline.clone(),
                user: meta.user.clone(), state: st.state, cpu_percent, rss_bytes, ram_percent,
                threads: st.threads, nice: st.nice, is_kernel_thread: pid == 2 || st.ppid == 2, uptime_secs,
            });
        }
        self.meta.retain(|pid, _| seen.contains(pid));
        self.prev_ticks.retain(|pid, _| seen.contains(pid));
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_proc_stat_line_handles_spaces_and_parentheses() {
        let line = "4210 (Web (Content) Worker) S 1200 4210 1200 0 -1 4194304 10 0 0 0 123 45 0 0 20 0 12 0 50000 1000000 8192 18446744073709551615 0 0 0 0 0 0 0 0 0 0 0 0 17 0 0 0 0 0 0";
        let (comm, st) = parse_proc_stat_line(line).unwrap();
        assert_eq!(comm, "Web (Content) Worker");
        assert_eq!(st.state, 'S');
        assert_eq!(st.ppid, 1200);
        assert_eq!(st.utime, 123);
        assert_eq!(st.stime, 45);
        assert_eq!(st.threads, 12);
        assert_eq!(st.starttime, 50000);
        assert_eq!(st.rss_pages, 8192);
    }

    #[test]
    fn resolve_display_name_expands_truncated_fifteen_char_comm() {
        assert_eq!(resolve_display_name("singularity-dae", "/home/u/.local/bin/singularity-daemon --flag"), "singularity-daemon");
        assert_eq!(resolve_display_name("firefox", "/usr/lib/firefox/firefox"), "firefox");
    }
}
