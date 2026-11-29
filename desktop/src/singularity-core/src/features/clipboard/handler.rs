use std::hash::{Hash, Hasher};
use crate::bridge::DeviceBridge;
use crate::error::Result;
use crate::features::clipboard::config::ClipboardConfig;
use crate::features::clipboard::state::ClipboardState;
use crate::host::HostBridge;

pub fn compute_hash(text: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

pub async fn handle_push_to_device(
    text: &str,
    config: &ClipboardConfig,
    state: &mut ClipboardState,
    device: Option<&DeviceBridge>,
    host: &HostBridge,
) -> Result<()> {
    if !config.enabled || state.is_paused || text.len() > config.max_size_bytes {
        return Ok(());
    }
    let hash = compute_hash(text);
    if state.is_echo(hash) {
        return Ok(());
    }
    state.record_sync(hash);
    host.clipboard().broadcast_local_clip(text).await?;
    if let Some(dev) = device {
        dev.shell().push_clipboard(text).await?;
    }
    Ok(())
}

pub async fn handle_remote_clip(
    text: &str,
    config: &ClipboardConfig,
    state: &mut ClipboardState,
    host: &HostBridge,
) -> Result<()> {
    if !config.enabled || state.is_paused || text.len() > config.max_size_bytes {
        return Ok(());
    }
    let hash = compute_hash(text);
    if state.is_echo(hash) {
        return Ok(());
    }
    state.record_sync(hash);
    host.clipboard().set_clipboard(text).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::sync::Arc;
    use tokio::sync::Mutex;
    use crate::host::HostClipboardPort;

    struct RecordingClipboard { host_clips: Mutex<Vec<String>>, local_clips: Mutex<Vec<String>> }

    #[async_trait]
    impl HostClipboardPort for RecordingClipboard {
        async fn set_clipboard(&self, text: &str) -> Result<()> {
            self.host_clips.lock().await.push(text.to_string());
            Ok(())
        }
        async fn broadcast_local_clip(&self, text: &str) -> Result<()> {
            self.local_clips.lock().await.push(text.to_string());
            Ok(())
        }
    }

    #[tokio::test]
    async fn clipboard_handlers_suppress_echo_and_route_via_bridges() {
        let port = Arc::new(RecordingClipboard {
            host_clips: Mutex::new(Vec::new()),
            local_clips: Mutex::new(Vec::new()),
        });
        let host = HostBridge::noop().with_clipboard(port.clone());
        let cfg = ClipboardConfig::default();
        let mut state = ClipboardState::new();

        handle_push_to_device("abc", &cfg, &mut state, None, &host).await.unwrap();
        handle_push_to_device("abc", &cfg, &mut state, None, &host).await.unwrap();
        assert_eq!(port.local_clips.lock().await.as_slice(), &["abc"]);

        handle_remote_clip("xyz", &cfg, &mut state, &host).await.unwrap();
        assert_eq!(port.host_clips.lock().await.as_slice(), &["xyz"]);
    }
}
