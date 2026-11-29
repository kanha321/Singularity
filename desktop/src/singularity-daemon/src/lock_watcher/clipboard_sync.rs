use std::time::Duration;
use tokio::sync::watch;
use crate::clipboard::ClipboardSyncState;
use crate::lock_watcher::stream::LockActions;
use crate::transport::{AdbTransport, SystemAdbTransport};

/// Updates lockscreen state in `ClipboardSyncState` and yields any locked-window clip to refresh on unlock.
pub fn sync_lock_clipboard_state(actions: &LockActions, clip_sync: &ClipboardSyncState) -> Option<String> {
    clip_sync.set_phone_locked(actions.phone_locked);
    if actions.phone_unlocked {
        let _ = clip_sync.retry_if_pending();
        return clip_sync.take_unlock_refresh();
    }
    None
}

/// Checks ADB link state after an AppBridge failure and wakes listeners if the transport stalled/dropped.
pub async fn notify_if_adb_unreachable(adb_address: &str, dead_link_tx: &watch::Sender<u64>) {
    let ok = tokio::time::timeout(Duration::from_secs(2), SystemAdbTransport.device_state(adb_address)).await;
    if !matches!(ok, Ok(Ok(ref state)) if state == "device") {
        dead_link_tx.send_modify(|v| *v = v.wrapping_add(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unlock_event_returns_refresh_for_locked_acked_clip_once() {
        let sync = ClipboardSyncState::new();
        let locked_actions = LockActions { phone_locked: true, ..Default::default() };
        assert!(sync_lock_clipboard_state(&locked_actions, &sync).is_none());

        assert!(sync.submit_local("locked-secret"));
        let (gen, text) = sync.next_to_send(0).unwrap();
        sync.mark_in_flight(1, gen, &text);
        sync.confirm_ack(1);

        let unlocked = LockActions { phone_locked: false, phone_unlocked: true, ..Default::default() };
        assert_eq!(sync_lock_clipboard_state(&unlocked, &sync).as_deref(), Some("locked-secret"));
        assert!(sync_lock_clipboard_state(&unlocked, &sync).is_none());
    }
}
