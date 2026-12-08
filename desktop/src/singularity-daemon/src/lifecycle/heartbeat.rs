use std::sync::Arc;
use std::time::Duration;
use async_trait::async_trait;
use tokio::sync::Notify;
use tokio::time::Instant;
use singularity_protocol::DisconnectReason;
use super::coordinator::SessionLifecycleCoordinator;
use super::probe::{LinkProbe, ProbeOutcome};

pub const FAST_HEARTBEAT_INTERVAL: Duration = Duration::from_millis(500);
pub const IDLE_HEARTBEAT_INTERVAL: Duration = Duration::from_millis(2000);
pub const TRANSIENT_PAUSE_GRACE: Duration = Duration::from_secs(2);

#[async_trait]
pub trait CadenceSource: Send + Sync {
    async fn fast_mode(&self) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeartbeatSignal {
    Paused,
    Resumed,
    Disconnected(DisconnectReason),
}

#[async_trait]
pub trait HeartbeatSink: Send + Sync {
    async fn on_signal(&self, sig: HeartbeatSignal);
}

#[async_trait]
impl HeartbeatSink for SessionLifecycleCoordinator {
    async fn on_signal(&self, sig: HeartbeatSignal) {
        match sig {
            HeartbeatSignal::Paused => self.set_transient_link_lost(true).await,
            HeartbeatSignal::Resumed => self.set_transient_link_lost(false).await,
            HeartbeatSignal::Disconnected(reason) => self.disconnect(reason).await,
        }
    }
}

pub(super) async fn monitor_with<P, C, S>(
    mut probe: P,
    serial: String,
    cadence: C,
    wake: Arc<Notify>,
    sink: S,
    grace_dur: Duration,
) where
    P: LinkProbe,
    C: CadenceSource,
    S: HeartbeatSink,
{
    let mut consecutive_timeouts = 0u8;
    let mut paused_at: Option<Instant> = None;

    loop {
        let interval = if paused_at.is_some() || cadence.fast_mode().await {
            FAST_HEARTBEAT_INTERVAL
        } else {
            IDLE_HEARTBEAT_INTERVAL
        };
        tokio::select! {
            _ = tokio::time::sleep(interval) => {}
            _ = wake.notified() => {
                if paused_at.is_none() && cadence.fast_mode().await {
                    // Check promptly when an Urgent feature becomes active.
                } else {
                    continue;
                }
            }
        }

        match probe.check(&serial).await {
            ProbeOutcome::Alive => {
                consecutive_timeouts = 0;
                if paused_at.take().is_some() {
                    sink.on_signal(HeartbeatSignal::Resumed).await;
                }
            }
            ProbeOutcome::HardFail => {
                sink.on_signal(HeartbeatSignal::Disconnected(DisconnectReason::TransportClosed)).await;
                break;
            }
            ProbeOutcome::TimedOut => {
                consecutive_timeouts = consecutive_timeouts.saturating_add(1);
                if paused_at.is_none() && consecutive_timeouts >= 2 {
                    paused_at = Some(Instant::now());
                    sink.on_signal(HeartbeatSignal::Paused).await;
                } else if paused_at.is_some_and(|t| t.elapsed() >= grace_dur) {
                    sink.on_signal(HeartbeatSignal::Disconnected(DisconnectReason::HeartbeatTimeout)).await;
                    break;
                }
            }
        }
    }
}

pub fn spawn_session_heartbeat(
    serial: String,
    coordinator: Arc<SessionLifecycleCoordinator>,
) -> tokio::task::JoinHandle<()> {
    struct CoordinatorCadence(Arc<SessionLifecycleCoordinator>);
    #[async_trait]
    impl CadenceSource for CoordinatorCadence {
        async fn fast_mode(&self) -> bool { self.0.requires_fast_heartbeat().await }
    }
    let wake = coordinator.cadence_wake();
    tokio::spawn(async move {
        monitor_with(
            super::probe::CombinedLinkProbe::default(),
            serial,
            CoordinatorCadence(Arc::clone(&coordinator)),
            wake,
            coordinator,
            TRANSIENT_PAUSE_GRACE,
        ).await;
    })
}

#[async_trait]
impl<T: HeartbeatSink + ?Sized> HeartbeatSink for Arc<T> {
    async fn on_signal(&self, sig: HeartbeatSignal) { (**self).on_signal(sig).await; }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tokio::sync::Mutex;

    struct FakeProbe(Mutex<VecDeque<ProbeOutcome>>);
    #[async_trait]
    impl LinkProbe for FakeProbe {
        async fn check(&mut self, _s: &str) -> ProbeOutcome {
            self.0.lock().await.pop_front().unwrap_or(ProbeOutcome::HardFail)
        }
    }
    struct FlagCadence(Arc<AtomicBool>);
    #[async_trait]
    impl CadenceSource for FlagCadence {
        async fn fast_mode(&self) -> bool { self.0.load(Ordering::Relaxed) }
    }
    struct LogSink(Mutex<Vec<HeartbeatSignal>>);
    #[async_trait]
    impl HeartbeatSink for LogSink {
        async fn on_signal(&self, sig: HeartbeatSignal) { self.0.lock().await.push(sig); }
    }

    #[tokio::test(start_paused = true)]
    async fn pauses_on_double_timeout_recovers_on_alive_and_drops_on_expired_grace() {
        let sink = Arc::new(LogSink(Mutex::new(Vec::new())));
        let wake = Arc::new(Notify::new());
        let fast = Arc::new(AtomicBool::new(true));
        let seq = VecDeque::from([
            ProbeOutcome::TimedOut, ProbeOutcome::Alive,
            ProbeOutcome::TimedOut, ProbeOutcome::TimedOut, ProbeOutcome::Alive,
            ProbeOutcome::TimedOut, ProbeOutcome::TimedOut, ProbeOutcome::TimedOut,
            ProbeOutcome::TimedOut, ProbeOutcome::TimedOut, ProbeOutcome::TimedOut,
        ]);
        monitor_with(FakeProbe(Mutex::new(seq)), "s".into(), FlagCadence(fast), wake, sink.clone(), Duration::from_secs(2)).await;
        let signals = sink.0.lock().await.clone();
        assert_eq!(signals, vec![
            HeartbeatSignal::Paused,
            HeartbeatSignal::Resumed,
            HeartbeatSignal::Paused,
            HeartbeatSignal::Disconnected(DisconnectReason::HeartbeatTimeout),
        ]);
    }
}
