mod parser;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use futures::future::join_all;
use tokio::process::Command;
use tokio::sync::RwLock;

#[allow(unused_imports)]
pub use self::parser::{
    get_default_gateway, parse_adb_devices_l, parse_proc_net_route,
    select_best_connected_device, should_attempt_connect, ConnectedAdbDevice,
};

const ADB_LIST_TIMEOUT: Duration = Duration::from_secs(2);
const ADB_CONNECT_TIMEOUT: Duration = Duration::from_millis(1200);
const DEAD_ADDR_COOLDOWN: Duration = Duration::from_secs(15);

static FAILED_CONNECTS: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();

fn cooldown_map() -> &'static Mutex<HashMap<String, Instant>> {
    FAILED_CONNECTS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn reset_connect_cooldown(addr: &str) {
    if let Ok(mut map) = cooldown_map().lock() {
        map.remove(addr);
    }
}

fn should_skip_connect(addr: &str) -> bool {
    let last = cooldown_map().lock().ok().and_then(|m| m.get(addr).copied());
    !should_attempt_connect(last, DEAD_ADDR_COOLDOWN)
}

fn record_connect_result(addr: &str, ok: bool) {
    if let Ok(mut map) = cooldown_map().lock() {
        if ok { map.remove(addr); } else { map.insert(addr.to_string(), Instant::now()); }
    }
}

pub async fn try_adb_connect(addr: &str) -> bool {
    let mut cmd = Command::new("adb");
    cmd.args(["connect", addr]).kill_on_drop(true);
    let ok = match tokio::time::timeout(ADB_CONNECT_TIMEOUT, cmd.output()).await {
        Ok(Ok(out)) => {
            let stdout = String::from_utf8_lossy(&out.stdout).to_lowercase();
            out.status.success()
                && !stdout.contains("cannot")
                && !stdout.contains("unable")
                && !stdout.contains("failed")
                && (stdout.contains("connected") || stdout.contains("already"))
        }
        _ => false,
    };
    record_connect_result(addr, ok);
    ok
}

async fn run_adb_devices_l() -> Option<String> {
    let mut cmd = Command::new("adb");
    cmd.args(["devices", "-l"]).kill_on_drop(true);
    let out = tokio::time::timeout(ADB_LIST_TIMEOUT, cmd.output()).await.ok()?.ok()?;
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

async fn fill_missing_models(devices: &mut [ConnectedAdbDevice]) {
    for dev in devices.iter_mut().filter(|d| d.model.is_none()) {
        let mut cmd = Command::new("adb");
        cmd.args(["-s", &dev.serial, "shell", "getprop", "ro.product.model"]).kill_on_drop(true);
        if let Ok(Ok(out)) = tokio::time::timeout(Duration::from_millis(800), cmd.output()).await {
            let m = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !m.is_empty() { dev.model = Some(m); }
        }
    }
}

pub async fn resolve_active_device(configured: &str) -> Option<String> {
    let stdout = run_adb_devices_l().await?;
    super::discovery::purge_offline_devices(&stdout).await;
    let mut devices = parse_adb_devices_l(&stdout);
    fill_missing_models(&mut devices).await;
    let preferred = super::pairing::get_preferred_device();

    if let Some(selected) = select_best_connected_device(configured, &devices, preferred.as_deref(), super::pairing::is_device_paired) {
        super::discovery::save_last_known_device(&selected);
        return Some(selected);
    }

    let mut candidates = Vec::new();
    let mut push_unique = |addr: String| {
        if addr.contains(':') && !candidates.contains(&addr) && !should_skip_connect(&addr) {
            candidates.push(addr);
        }
    };
    if configured != "auto" { push_unique(configured.to_string()); }
    if let Some(last) = super::discovery::get_last_known_device() { push_unique(last); }
    if let Some(pref) = preferred.clone() { push_unique(pref); }
    if configured == "auto" {
        if let Some(gw) = get_default_gateway() { push_unique(format!("{gw}:5555")); }
    }
    if candidates.is_empty() { return None; }

    let results = join_all(candidates.iter().map(|c| try_adb_connect(c))).await;
    if !results.into_iter().any(|ok| ok) { return None; }

    let refreshed = run_adb_devices_l().await?;
    let mut devices = parse_adb_devices_l(&refreshed);
    fill_missing_models(&mut devices).await;
    let selected = select_best_connected_device(configured, &devices, preferred.as_deref(), super::pairing::is_device_paired)?;
    super::discovery::save_last_known_device(&selected);
    Some(selected)
}

#[allow(dead_code)]
pub async fn resolve_or_wait_device(active_device: &Arc<RwLock<String>>, max_wait_secs: u64) -> Option<String> {
    let current = active_device.read().await.clone();
    if current != "auto" { return Some(current); }
    let start = Instant::now();
    let max_dur = Duration::from_secs(max_wait_secs);
    while start.elapsed() < max_dur {
        if let Some(dev) = resolve_active_device("auto").await {
            *active_device.write().await = dev.clone();
            return Some(dev);
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cooldown_skips_recent_failure_and_reset_clears() {
        let addr = "10.255.255.1:5555";
        record_connect_result(addr, false);
        assert!(should_skip_connect(addr));
        reset_connect_cooldown(addr);
        assert!(!should_skip_connect(addr));
    }
}
