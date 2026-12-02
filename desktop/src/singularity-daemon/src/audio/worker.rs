use std::time::Instant;
use tokio::process::Child;
use crate::audio::health::{
    decide_recovery, is_stream_healthy, next_failure_count, probe_active_stream, RecoveryAction,
};
use crate::audio::scrcpy_proc::{respawn_audio_child, terminate_worker_child};
use crate::audio::volume::{find_scrcpy_sink_input, move_sink_input};
use crate::error::Result;

pub struct AudioWorker {
    serial: Option<String>,
    desired_sink: Option<String>,
    current_sink: Option<String>,
    child: Option<Child>,
    started_at: Option<Instant>,
    last_restart: Option<Instant>,
    last_sink_probe: Option<Instant>,
    consecutive_fast_failures: u32,
    low_latency: bool,
    laptop_to_phone_active: bool,
}

impl AudioWorker {
    pub fn new() -> Self {
        Self {
            serial: None, desired_sink: None, current_sink: None, child: None,
            started_at: None, last_restart: None, last_sink_probe: None,
            consecutive_fast_failures: 0, low_latency: false, laptop_to_phone_active: false,
        }
    }

    #[allow(dead_code)]
    pub fn current_sink(&self) -> Option<&str> { self.current_sink.as_deref() }
    #[allow(dead_code)]
    pub fn is_low_latency(&self) -> bool { self.low_latency }

    pub fn is_active(&mut self) -> bool {
        self.child.as_mut().is_some_and(|c| c.try_wait().ok().flatten().is_none())
    }

    pub fn set_laptop_to_phone(&mut self, active: bool) {
        self.desired_sink = None;
        self.laptop_to_phone_active = active;
    }

    /// Returns the intended active phone audio route for state reconciliation on Android.
    pub fn active_phone_sink(&mut self) -> Option<String> {
        self.reap_dead_child();
        if self.laptop_to_phone_active { Some("singularity_phone_sink".to_string()) } else { self.desired_sink.clone() }
    }

    pub async fn set_low_latency(&mut self, low_latency: bool) -> Result<()> {
        if self.low_latency == low_latency { return Ok(()); }
        self.low_latency = low_latency;
        if self.is_active() {
            if let (Some(serial), Some(sink)) = (self.serial.clone(), self.current_sink.clone()) {
                self.respawn(&serial, &sink).await?;
            }
        }
        Ok(())
    }

    pub async fn set_target_sink(&mut self, serial: &str, sink_name: &str) -> Result<()> {
        self.laptop_to_phone_active = false;
        self.desired_sink = Some(sink_name.to_string());
        self.consecutive_fast_failures = 0;
        if serial.trim().is_empty() || serial == "auto" { return Ok(()); }
        self.serial = Some(serial.to_string());
        self.reap_dead_child();

        let pid = self.child.as_ref().and_then(|c| c.id());
        if self.is_active() && is_stream_healthy(serial, pid, self.started_at).await {
            if self.current_sink.as_deref() == Some(sink_name) { return Ok(()); }
            if let Some(id) = find_scrcpy_sink_input(pid).await {
                if move_sink_input(id, sink_name).await.is_ok() {
                    self.current_sink = Some(sink_name.to_string());
                    return Ok(());
                }
            }
        }
        self.respawn(serial, sink_name).await
    }

    /// Detects exited or zombie scrcpy audio streams and self-heals when desired_sink is set.
    pub async fn ensure_healthy(&mut self, serial: &str) -> Result<()> {
        let Some(target) = self.desired_sink.clone() else { return Ok(()); };
        self.serial = Some(serial.to_string());
        self.reap_dead_child();

        if self.is_active() {
            let pid = self.child.as_ref().and_then(|c| c.id());
            if probe_active_stream(serial, pid, self.started_at, &mut self.last_sink_probe).await {
                return Ok(());
            }
            tracing::warn!(target: "audio_worker", sink = %target, "Detected dead phone scrcpy-server; recovering");
            self.stop_child_only().await;
            self.consecutive_fast_failures = next_failure_count(self.started_at.take(), self.consecutive_fast_failures, Instant::now());
        }

        match decide_recovery(self.consecutive_fast_failures, self.last_restart, Instant::now()) {
            RecoveryAction::GiveUp => {
                tracing::warn!(target: "audio_worker", sink = %target, failures = self.consecutive_fast_failures, "Audio stream failed repeatedly; resetting route");
                self.desired_sink = None;
                self.current_sink = None;
                Ok(())
            }
            RecoveryAction::WaitCooldown => Ok(()),
            RecoveryAction::Respawn => {
                tracing::info!(target: "audio_worker", sink = %target, "Self-healing phone audio stream");
                self.respawn(serial, &target).await
            }
        }
    }

    pub async fn stop(&mut self) {
        self.desired_sink = None;
        self.laptop_to_phone_active = false;
        self.consecutive_fast_failures = 0;
        self.stop_child_only().await;
        if let Some(serial) = self.serial.take() {
            tokio::spawn(async move { crate::companion::kill_audio(&serial).await; });
        }
    }

    fn reap_dead_child(&mut self) {
        if self.child.as_mut().is_some_and(|c| !matches!(c.try_wait(), Ok(None))) {
            self.child = None;
            self.current_sink = None;
            self.consecutive_fast_failures = next_failure_count(self.started_at.take(), self.consecutive_fast_failures, Instant::now());
        }
    }

    async fn stop_child_only(&mut self) {
        if let Some(mut child) = self.child.take() { terminate_worker_child(&mut child).await; }
        self.current_sink = None;
    }

    async fn respawn(&mut self, serial: &str, sink_name: &str) -> Result<()> {
        self.current_sink = None;
        let child = respawn_audio_child(&mut self.child, serial, sink_name, self.low_latency).await?;
        let now = Instant::now();
        self.child = Some(child);
        self.current_sink = Some(sink_name.to_string());
        self.started_at = Some(now);
        self.last_restart = Some(now);
        self.last_sink_probe = Some(now);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_worker_initial_state() {
        let mut worker = AudioWorker::new();
        assert!(!worker.is_active());
        assert_eq!(worker.current_sink(), None);
        assert_eq!(worker.active_phone_sink(), None);
        assert!(!worker.is_low_latency());
    }

    #[test]
    fn set_laptop_to_phone_toggles_active_phone_sink() {
        let mut worker = AudioWorker::new();
        worker.set_laptop_to_phone(true);
        assert_eq!(worker.active_phone_sink().as_deref(), Some("singularity_phone_sink"));
        worker.set_laptop_to_phone(false);
        assert_eq!(worker.active_phone_sink(), None);
    }

    #[tokio::test]
    async fn set_target_sink_with_empty_serial_defers_spawn_to_ensure_healthy() {
        let mut worker = AudioWorker::new();
        worker.set_target_sink("", "alsa_output.hdmi").await.unwrap();
        assert_eq!(worker.active_phone_sink().as_deref(), Some("alsa_output.hdmi"));
        assert!(!worker.is_active());
    }
}
