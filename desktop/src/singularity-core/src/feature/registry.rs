mod lifecycle;

use std::sync::{Arc, RwLock as StdRwLock};
use tokio::sync::Mutex;
use singularity_protocol::{
    CommandResponse, DisconnectTier, FeatureCommand, FeatureState, FeatureStatus, PauseReason,
};
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::event::DeviceEvent;
use crate::feature::traits::{Feature, FeatureContext};
use crate::host::HostBridge;

pub(super) struct FeatureSlot {
    pub(super) id: &'static str,
    pub(super) tier: DisconnectTier,
    show_in_status: bool,
    pub(super) inner: Arc<Mutex<Box<dyn Feature>>>,
    cached_status: StdRwLock<FeatureStatus>,
}

impl FeatureSlot {
    pub(super) fn refresh_cached(&self, feat: &dyn Feature) {
        if let Ok(mut cache) = self.cached_status.write() {
            *cache = feat.status();
        }
    }
}

/// Registry managing pluggable features with per-feature lock isolation and staged lifecycle.
pub struct FeatureRegistry {
    slots: Vec<FeatureSlot>,
}

impl FeatureRegistry {
    pub fn new() -> Self {
        Self { slots: Vec::new() }
    }

    pub fn register(&mut self, feature: Box<dyn Feature>) {
        let id = feature.id();
        let tier = feature.disconnect_tier();
        let show_in_status = feature.show_in_status();
        let initial = feature.status();
        self.slots.push(FeatureSlot {
            id,
            tier,
            show_in_status,
            inner: Arc::new(Mutex::new(feature)),
            cached_status: StdRwLock::new(initial),
        });
    }

    pub fn tier_of(&self, id: &str) -> Option<DisconnectTier> {
        self.slots.iter().find(|s| s.id == id).map(|s| s.tier)
    }

    /// Returns cached/non-blocking statuses for all status-visible features.
    pub fn statuses(&self) -> Vec<FeatureStatus> {
        self.slots
            .iter()
            .filter(|s| s.show_in_status)
            .map(|slot| {
                if let Ok(guard) = slot.inner.try_lock() {
                    let st = guard.status();
                    slot.refresh_cached(&**guard);
                    st
                } else {
                    slot.cached_status.read().map(|g| g.clone()).unwrap_or(FeatureStatus {
                        id: slot.id.into(),
                        name: slot.id.into(),
                        state: FeatureState::Active,
                    })
                }
            })
            .collect()
    }

    pub async fn requires_fast_heartbeat(&self, host: &HostBridge) -> bool {
        lifecycle::requires_fast_heartbeat(&self.slots, host).await
    }

    pub async fn on_connected(&self, device: &DeviceBridge, host: &HostBridge) {
        lifecycle::dispatch_connected(&self.slots, device, host).await;
    }

    pub async fn on_paused(&self, reason: PauseReason, host: &HostBridge) {
        lifecycle::dispatch_paused(&self.slots, reason, host).await;
    }

    pub async fn on_resumed(&self, device: &DeviceBridge, host: &HostBridge) {
        lifecycle::dispatch_resumed(&self.slots, device, host).await;
    }

    pub async fn on_disconnected(&self, host: &HostBridge) {
        lifecycle::dispatch_disconnected(&self.slots, host).await;
    }

    pub async fn dispatch_event(&self, event: &DeviceEvent, ctx: &FeatureContext<'_>) {
        for slot in &self.slots {
            let mut guard = slot.inner.lock().await;
            if let Err(e) = guard.on_event(event, ctx).await {
                tracing::warn!(feature = slot.id, error = %e, "Feature on_event failed");
            }
            if let Ok(mut cache) = slot.cached_status.write() { *cache = guard.status(); }
        }
    }

    pub async fn dispatch_command(
        &self,
        cmd: &FeatureCommand,
        ctx: &FeatureContext<'_>,
    ) -> Result<CommandResponse> {
        let Some(slot) = self.slots.iter().find(|s| s.id == cmd.target_feature) else {
            return Ok(CommandResponse::Unsupported);
        };
        let mut guard = slot.inner.lock().await;
        let res = guard.on_command(cmd, ctx).await;
        if let Ok(mut cache) = slot.cached_status.write() { *cache = guard.status(); }
        res
    }
}

impl Default for FeatureRegistry {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use crate::bridge::{DeviceInfo, ShellBridge};

    struct TestFeature { id: &'static str, counter: Arc<AtomicUsize> }

    #[async_trait]
    impl Feature for TestFeature {
        fn id(&self) -> &'static str { self.id }
        fn name(&self) -> &'static str { "Test Feature" }
        fn status(&self) -> FeatureStatus {
            FeatureStatus { id: self.id.into(), name: self.name().into(), state: FeatureState::Active }
        }
        async fn on_connected(&mut self, _d: &DeviceBridge, _h: &HostBridge) -> Result<()> { Ok(()) }
        async fn on_disconnected(&mut self, _h: &HostBridge) -> Result<()> { Ok(()) }
        async fn on_event(&mut self, _ev: &DeviceEvent, _ctx: &FeatureContext<'_>) -> Result<()> {
            self.counter.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
        async fn on_command(&mut self, cmd: &FeatureCommand, _ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
            Ok(CommandResponse::Ok(serde_json::json!({ "action": cmd.action })))
        }
    }

    struct SlowFeature { notify: Arc<tokio::sync::Notify> }

    #[async_trait]
    impl Feature for SlowFeature {
        fn id(&self) -> &'static str { "slow" }
        fn name(&self) -> &'static str { "Slow Feature" }
        fn status(&self) -> FeatureStatus {
            FeatureStatus { id: "slow".into(), name: "Slow Feature".into(), state: FeatureState::Active }
        }
        async fn on_connected(&mut self, _d: &DeviceBridge, _h: &HostBridge) -> Result<()> { Ok(()) }
        async fn on_disconnected(&mut self, _h: &HostBridge) -> Result<()> { Ok(()) }
        async fn on_event(&mut self, _ev: &DeviceEvent, _ctx: &FeatureContext<'_>) -> Result<()> { Ok(()) }
        async fn on_command(&mut self, _cmd: &FeatureCommand, _ctx: &FeatureContext<'_>) -> Result<CommandResponse> {
            self.notify.notified().await;
            Ok(CommandResponse::Ok(serde_json::json!({ "done": true })))
        }
    }

    #[tokio::test]
    async fn registry_dispatches_events_and_commands_without_cross_feature_blocking() {
        let counter = Arc::new(AtomicUsize::new(0));
        let notify = Arc::new(tokio::sync::Notify::new());

        let mut registry = FeatureRegistry::new();
        registry.register(Box::new(TestFeature { id: "fast", counter: counter.clone() }));
        registry.register(Box::new(SlowFeature { notify: notify.clone() }));
        let registry = Arc::new(registry);

        let info = DeviceInfo { serial: "s".into(), model: "m".into(), android_version: "16".into() };
        let device = DeviceBridge::new(info, None, Arc::new(ShellBridge::new()), None);
        let host = HostBridge::noop();
        let ctx = FeatureContext::new(Some(&device), &host);

        registry.dispatch_event(&DeviceEvent::StorageUnmounted, &ctx).await;
        assert_eq!(counter.load(Ordering::SeqCst), 1);

        let reg_clone = registry.clone();
        let slow_task = tokio::spawn(async move {
            let h = HostBridge::noop();
            let c = FeatureContext::new(None, &h);
            reg_clone.dispatch_command(&FeatureCommand {
                target_feature: "slow".into(), action: "wait".into(), payload: serde_json::Value::Null,
            }, &c).await.unwrap()
        });

        tokio::task::yield_now().await;
        assert_eq!(registry.statuses().len(), 2);
        let fast_resp = registry.dispatch_command(&FeatureCommand {
            target_feature: "fast".into(), action: "ping".into(), payload: serde_json::Value::Null,
        }, &ctx).await.unwrap();
        assert!(matches!(fast_resp, CommandResponse::Ok(_)));

        notify.notify_one();
        assert!(matches!(slow_task.await.unwrap(), CommandResponse::Ok(_)));
    }
}
