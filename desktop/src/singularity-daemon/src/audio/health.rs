use std::time::{Duration, Instant};
use crate::audio::volume::find_scrcpy_sink_input;

pub const STREAM_STARTUP_GRACE: Duration = Duration::from_secs(3);
pub const SINK_PROBE_INTERVAL: Duration = Duration::from_secs(3);
pub const FAST_FAILURE_THRESHOLD: Duration = Duration::from_secs(4);
pub const RESTART_COOLDOWN: Duration = Duration::from_secs(2);
pub const MAX_CONSECUTIVE_FAST_FAILURES: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryAction {
    Respawn,
    WaitCooldown,
    GiveUp,
}

/// Computes consecutive fast-failure count after an active stream exits or stalls.
pub fn next_failure_count(started_at: Option<Instant>, prev_failures: u32, now: Instant) -> u32 {
    match started_at {
        Some(start) if now.saturating_duration_since(start) < FAST_FAILURE_THRESHOLD => {
            prev_failures.saturating_add(1)
        }
        Some(_) => 0,
        None => prev_failures,
    }
}

/// Decides whether a dropped stream should respawn immediately, wait cooldown, or abort.
pub fn decide_recovery(fast_failures: u32, last_restart: Option<Instant>, now: Instant) -> RecoveryAction {
    if fast_failures >= MAX_CONSECUTIVE_FAST_FAILURES {
        return RecoveryAction::GiveUp;
    }
    if let Some(prev) = last_restart {
        if now.saturating_duration_since(prev) < RESTART_COOLDOWN {
            return RecoveryAction::WaitCooldown;
        }
    }
    RecoveryAction::Respawn
}

/// Checks remote companion audio PIDs and (past startup grace) the PipeWire scrcpy sink-input.
pub async fn is_stream_healthy(serial: &str, pid: Option<u32>, started_at: Option<Instant>) -> bool {
    if crate::companion::has_live_audio_server(serial).await == Some(false) {
        return false;
    }
    let in_grace = started_at.is_some_and(|t| t.elapsed() < STREAM_STARTUP_GRACE);
    in_grace || find_scrcpy_sink_input(pid).await.is_some()
}

/// Periodically probes an active scrcpy process to confirm audio routing has not gone stale.
pub async fn probe_active_stream(
    serial: &str,
    pid: Option<u32>,
    started_at: Option<Instant>,
    last_probe: &mut Option<Instant>,
) -> bool {
    let past_grace = started_at.is_some_and(|t| t.elapsed() >= STREAM_STARTUP_GRACE);
    let probe_due = last_probe.is_none_or(|t| t.elapsed() >= SINK_PROBE_INTERVAL);
    if !(past_grace && probe_due) {
        return true;
    }
    *last_probe = Some(Instant::now());
    if find_scrcpy_sink_input(pid).await.is_some() {
        return true;
    }
    crate::companion::has_live_audio_server(serial).await != Some(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_failure_count_increments_on_fast_exit_and_resets_after_stable_run() {
        let base = Instant::now();
        assert_eq!(next_failure_count(Some(base), 0, base + Duration::from_secs(1)), 1);
        assert_eq!(next_failure_count(Some(base), 1, base + Duration::from_secs(3)), 2);
        assert_eq!(next_failure_count(Some(base), 2, base + Duration::from_secs(10)), 0);
        assert_eq!(next_failure_count(None, 2, base), 2);
    }

    #[test]
    fn decide_recovery_enforces_cooldown_and_max_failures() {
        let now = Instant::now();
        assert_eq!(decide_recovery(0, None, now), RecoveryAction::Respawn);
        assert_eq!(decide_recovery(1, Some(now), now + Duration::from_secs(1)), RecoveryAction::WaitCooldown);
        assert_eq!(decide_recovery(1, Some(now), now + Duration::from_secs(3)), RecoveryAction::Respawn);
        assert_eq!(decide_recovery(MAX_CONSECUTIVE_FAST_FAILURES, None, now), RecoveryAction::GiveUp);
    }
}
