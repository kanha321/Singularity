use std::sync::Arc;
use tokio::sync::RwLock;
use singularity_core::DeviceBridge;

/// Shared handle to the currently connected device's composite 3-bridge facade.
pub type SharedDeviceBridge = Arc<RwLock<Option<Arc<DeviceBridge>>>>;

pub fn new_shared_device_bridge() -> SharedDeviceBridge {
    Arc::new(RwLock::new(None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn shared_device_bridge_starts_empty() {
        let slot = new_shared_device_bridge();
        assert!(slot.read().await.is_none());
    }
}
