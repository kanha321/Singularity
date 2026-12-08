use std::sync::Arc;
use tokio::sync::{watch, Mutex, Notify};
use singularity_core::{DeviceBridge, FeatureRegistry, HostBridge};
use singularity_protocol::{DisconnectReason, PauseReason, SessionPhase};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSnapshot {
    pub serial: Option<String>,
    pub phase: SessionPhase,
    pub generation: u64,
}

struct CoordinatorInner {
    serial: Option<String>,
    phase: SessionPhase,
    generation: u64,
    device: Option<Arc<DeviceBridge>>,
    screen_locked: bool,
    link_lost: bool,
}

/// Unified Android-style session lifecycle coordinator driving all features and transport listeners.
pub struct SessionLifecycleCoordinator {
    registry: Arc<FeatureRegistry>,
    host: Arc<HostBridge>,
    cadence_wake: Arc<Notify>,
    state_tx: watch::Sender<SessionSnapshot>,
    _state_rx: watch::Receiver<SessionSnapshot>,
    inner: Mutex<CoordinatorInner>,
}

impl SessionLifecycleCoordinator {
    pub fn new(registry: Arc<FeatureRegistry>, host: Arc<HostBridge>) -> Arc<Self> {
        let init = SessionSnapshot { serial: None, phase: SessionPhase::Disconnected, generation: 0 };
        let (state_tx, state_rx) = watch::channel(init);
        Arc::new(Self {
            registry,
            host,
            cadence_wake: Arc::new(Notify::new()),
            state_tx,
            _state_rx: state_rx,
            inner: Mutex::new(CoordinatorInner {
                serial: None,
                phase: SessionPhase::Disconnected,
                generation: 0,
                device: None,
                screen_locked: false,
                link_lost: false,
            }),
        })
    }

    pub fn subscribe(&self) -> watch::Receiver<SessionSnapshot> { self.state_tx.subscribe() }
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn snapshot(&self) -> SessionSnapshot { self.state_tx.borrow().clone() }
    pub fn cadence_wake(&self) -> Arc<Notify> { Arc::clone(&self.cadence_wake) }
    pub async fn requires_fast_heartbeat(&self) -> bool { self.registry.requires_fast_heartbeat(&self.host).await }

    fn publish(&self, inner: &CoordinatorInner) {
        let _ = self.state_tx.send(SessionSnapshot {
            serial: inner.serial.clone(),
            phase: inner.phase,
            generation: inner.generation,
        });
    }

    pub async fn begin_connecting(&self, serial: &str) {
        let mut g = self.inner.lock().await;
        g.generation = g.generation.wrapping_add(1);
        g.serial = Some(serial.to_string());
        g.phase = SessionPhase::Connecting;
        g.screen_locked = false;
        g.link_lost = false;
        self.publish(&g);
    }

    pub async fn mark_connected(&self, serial: &str, device: Arc<DeviceBridge>) {
        let mut g = self.inner.lock().await;
        g.serial = Some(serial.to_string());
        g.device = Some(Arc::clone(&device));
        g.screen_locked = false;
        g.link_lost = false;
        self.registry.on_connected(&device, &self.host).await;
        g.phase = SessionPhase::Connected;
        self.publish(&g);
    }

    pub async fn set_screen_locked(&self, locked: bool) {
        let mut g = self.inner.lock().await;
        if g.screen_locked == locked { return; }
        g.screen_locked = locked;
        self.reconcile_pause_state(&mut g, PauseReason::WorkstationLocked).await;
    }

    pub async fn set_transient_link_lost(&self, lost: bool) {
        let mut g = self.inner.lock().await;
        if g.link_lost == lost { return; }
        g.link_lost = lost;
        self.reconcile_pause_state(&mut g, PauseReason::TransientLinkLoss).await;
    }

    async fn reconcile_pause_state(&self, g: &mut CoordinatorInner, trigger: PauseReason) {
        let active = matches!(g.phase, SessionPhase::Connected | SessionPhase::Paused(_));
        if !active { return; }
        if g.screen_locked || g.link_lost {
            let reason = if g.link_lost { PauseReason::TransientLinkLoss } else { trigger };
            g.phase = SessionPhase::Paused(reason);
            self.publish(g);
            self.registry.on_paused(reason, &self.host).await;
        } else if let Some(ref dev) = g.device {
            if matches!(g.phase, SessionPhase::Paused(_)) {
                self.registry.on_resumed(dev, &self.host).await;
                g.phase = SessionPhase::Connected;
                self.publish(g);
            }
        }
    }

    pub async fn disconnect(&self, reason: DisconnectReason) {
        let mut g = self.inner.lock().await;
        if matches!(g.phase, SessionPhase::Disconnected | SessionPhase::Disconnecting(_)) { return; }
        g.screen_locked = false;
        g.link_lost = false;
        g.phase = SessionPhase::Disconnecting(reason);
        self.publish(&g);
        g.device = None;
        self.registry.on_disconnected(&self.host).await;
        g.serial = None;
        g.phase = SessionPhase::Disconnected;
        self.publish(&g);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use singularity_core::bridge::{DeviceInfo, ShellBridge};
    use singularity_core::builtin_registry;

    #[tokio::test]
    async fn coordinator_tracks_connect_lock_pause_resume_and_disconnect() {
        let reg = Arc::new(builtin_registry());
        let host = Arc::new(HostBridge::noop());
        let coord = SessionLifecycleCoordinator::new(reg, host);
        let mut rx = coord.subscribe();

        coord.begin_connecting("dev1").await;
        assert_eq!(rx.borrow_and_update().phase, SessionPhase::Connecting);

        let dev = Arc::new(DeviceBridge::unrooted(
            DeviceInfo { serial: "dev1".into(), model: "POCO".into(), android_version: "16".into() },
            Arc::new(ShellBridge::new()),
            None,
        ));
        coord.mark_connected("dev1", dev).await;
        assert_eq!(rx.borrow_and_update().phase, SessionPhase::Connected);

        coord.set_screen_locked(true).await;
        assert_eq!(rx.borrow_and_update().phase, SessionPhase::Paused(PauseReason::WorkstationLocked));

        coord.set_screen_locked(false).await;
        assert_eq!(rx.borrow_and_update().phase, SessionPhase::Connected);

        coord.disconnect(DisconnectReason::TransportClosed).await;
        assert_eq!(coord.snapshot().phase, SessionPhase::Disconnected);
        assert!(coord.snapshot().serial.is_none());
    }
}
