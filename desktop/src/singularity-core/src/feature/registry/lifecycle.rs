use futures::future::join_all;
use singularity_protocol::{DisconnectTier, PauseReason};
use crate::bridge::DeviceBridge;
use crate::host::HostBridge;
use super::FeatureSlot;

const ALL_TIERS: [DisconnectTier; 3] = [
    DisconnectTier::Urgent,
    DisconnectTier::Normal,
    DisconnectTier::DeferredTeardown,
];

pub(super) async fn dispatch_connected(slots: &[FeatureSlot], device: &DeviceBridge, host: &HostBridge) {
    for slot in slots {
        let mut guard = slot.inner.lock().await;
        if let Err(e) = guard.on_connected(device, host).await {
            tracing::warn!(feature = slot.id, error = %e, "Feature on_connected failed");
        }
        slot.refresh_cached(&**guard);
    }
}

pub(super) async fn dispatch_paused(slots: &[FeatureSlot], reason: PauseReason, host: &HostBridge) {
    for tier in [DisconnectTier::Urgent, DisconnectTier::Normal] {
        join_all(slots.iter().filter(|s| s.tier == tier).map(|slot| async move {
            let mut guard = slot.inner.lock().await;
            if let Err(e) = guard.on_paused(reason, host).await {
                tracing::warn!(feature = slot.id, ?reason, error = %e, "Feature on_paused failed");
            }
            slot.refresh_cached(&**guard);
        })).await;
    }
}

pub(super) async fn dispatch_resumed(slots: &[FeatureSlot], device: &DeviceBridge, host: &HostBridge) {
    for tier in ALL_TIERS {
        join_all(slots.iter().filter(|s| s.tier == tier).map(|slot| async move {
            let mut guard = slot.inner.lock().await;
            if let Err(e) = guard.on_resumed(device, host).await {
                tracing::warn!(feature = slot.id, error = %e, "Feature on_resumed failed");
            }
            slot.refresh_cached(&**guard);
        })).await;
    }
}

pub(super) async fn dispatch_disconnected(slots: &[FeatureSlot], host: &HostBridge) {
    for tier in ALL_TIERS {
        join_all(slots.iter().filter(|s| s.tier == tier).map(|slot| async move {
            let mut guard = slot.inner.lock().await;
            if let Err(e) = guard.on_disconnected(host).await {
                tracing::warn!(feature = slot.id, ?tier, error = %e, "Feature on_disconnected failed");
            }
            slot.refresh_cached(&**guard);
        })).await;
    }
}

pub(super) async fn requires_fast_heartbeat(slots: &[FeatureSlot], host: &HostBridge) -> bool {
    for slot in slots.iter().filter(|s| s.tier == DisconnectTier::Urgent) {
        if let Ok(guard) = slot.inner.try_lock() {
            if guard.requires_fast_heartbeat(host).await {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex as StdMutex};
    use async_trait::async_trait;
    use tokio::sync::Mutex;
    use crate::bridge::{DeviceInfo, ShellBridge};
    use crate::error::Result;
    use crate::event::DeviceEvent;
    use crate::feature::{
        DisconnectTier, Feature, FeatureContext, FeatureRegistry, FeatureState, FeatureStatus,
        PauseReason,
    };
    use crate::host::HostBridge;

    struct TimedTierFeature {
        id: &'static str,
        tier: DisconnectTier,
        fast_hb: bool,
        log: Arc<StdMutex<Vec<String>>>,
        gate: Option<Arc<tokio::sync::Notify>>,
    }

    #[async_trait]
    impl Feature for TimedTierFeature {
        fn id(&self) -> &'static str { self.id }
        fn name(&self) -> &'static str { self.id }
        fn disconnect_tier(&self) -> DisconnectTier { self.tier }
        async fn requires_fast_heartbeat(&self, _host: &HostBridge) -> bool { self.fast_hb }
        fn status(&self) -> FeatureStatus {
            FeatureStatus { id: self.id.into(), name: self.id.into(), state: FeatureState::Active }
        }
        async fn on_connected(&mut self, _d: &crate::bridge::DeviceBridge, _h: &HostBridge) -> Result<()> { Ok(()) }
        async fn on_paused(&mut self, reason: PauseReason, _h: &HostBridge) -> Result<()> {
            self.log.lock().unwrap().push(format!("{}:paused:{reason:?}", self.id));
            Ok(())
        }
        async fn on_resumed(&mut self, _d: &crate::bridge::DeviceBridge, _h: &HostBridge) -> Result<()> {
            self.log.lock().unwrap().push(format!("{}:resumed", self.id));
            Ok(())
        }
        async fn on_disconnected(&mut self, _h: &HostBridge) -> Result<()> {
            if let Some(g) = &self.gate { g.notified().await; }
            self.log.lock().unwrap().push(format!("{}:disconnected", self.id));
            Ok(())
        }
        async fn on_event(&mut self, _e: &DeviceEvent, _c: &FeatureContext<'_>) -> Result<()> { Ok(()) }
    }

    #[tokio::test]
    async fn urgent_features_disconnect_before_deferred_and_pause_skips_storage() {
        let log = Arc::new(StdMutex::new(Vec::new()));
        let mut reg = FeatureRegistry::new();
        reg.register(Box::new(TimedTierFeature {
            id: "storage", tier: DisconnectTier::DeferredTeardown, fast_hb: false, log: log.clone(), gate: None,
        }));
        reg.register(Box::new(TimedTierFeature {
            id: "normal", tier: DisconnectTier::Normal, fast_hb: false, log: log.clone(), gate: None,
        }));
        reg.register(Box::new(TimedTierFeature {
            id: "input", tier: DisconnectTier::Urgent, fast_hb: true, log: log.clone(), gate: None,
        }));

        let info = DeviceInfo { serial: "s".into(), model: "m".into(), android_version: "16".into() };
        let dev = crate::bridge::DeviceBridge::new(info, None, Arc::new(ShellBridge::new()), None);
        let host = HostBridge::noop();
        let _keep = Mutex::new(());

        assert!(reg.requires_fast_heartbeat(&host).await);
        reg.on_paused(PauseReason::TransientLinkLoss, &host).await;
        reg.on_resumed(&dev, &host).await;
        reg.on_disconnected(&host).await;

        let events = log.lock().unwrap().clone();
        assert_eq!(events[0], "input:paused:TransientLinkLoss");
        assert_eq!(events[1], "normal:paused:TransientLinkLoss");
        assert!(!events.iter().take(2).any(|e| e.starts_with("storage:paused")));
        let dis_pos_input = events.iter().position(|e| e == "input:disconnected").unwrap();
        let dis_pos_normal = events.iter().position(|e| e == "normal:disconnected").unwrap();
        let dis_pos_storage = events.iter().position(|e| e == "storage:disconnected").unwrap();
        assert!(dis_pos_input < dis_pos_normal && dis_pos_normal < dis_pos_storage);
    }
}
