use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::Instant;
use singularity_core::features::clipboard::compute_hash;
use super::queue::{PendingClip, SyncInner, DEFAULT_PENDING_CLIP_TTL};

/// Coordinates queued PC-to-Phone clips, ACK confirmation, lockscreen refresh, and echo filtering.
pub struct ClipboardSyncState {
    inner: Mutex<SyncInner>,
    pending_ttl: Option<Duration>,
    local_tx: watch::Sender<u64>,
    ack_tx: watch::Sender<u64>,
}

impl ClipboardSyncState {
    pub fn new() -> Self { Self::with_pending_ttl(Some(DEFAULT_PENDING_CLIP_TTL)) }

    pub fn with_pending_ttl(pending_ttl: Option<Duration>) -> Self {
        let (local_tx, _) = watch::channel(0u64);
        let (ack_tx, _) = watch::channel(0u64);
        Self { inner: Mutex::new(SyncInner::default()), pending_ttl, local_tx, ack_tx }
    }

    pub fn subscribe_local(&self) -> watch::Receiver<u64> { self.local_tx.subscribe() }
    pub fn subscribe_ack(&self) -> watch::Receiver<u64> { self.ack_tx.subscribe() }
    pub fn set_phone_locked(&self, locked: bool) { self.inner.lock().unwrap().phone_locked = locked; }

    /// Records a local PC clipboard update unless it echoes a recent Android push.
    pub fn submit_local(&self, text: &str) -> bool {
        if text.is_empty() { return false; }
        let hash = compute_hash(text);
        let mut inner = self.inner.lock().unwrap();
        if inner.echo.is_echo_from_phone(hash) { return false; }
        inner.generation += 1;
        let gen = inner.generation;
        inner.pending = Some(PendingClip {
            gen, text: text.to_string(), created_at: Instant::now(), acked: false, needs_unlock_refresh: false,
        });
        drop(inner);
        self.local_tx.send_modify(|v| *v = v.wrapping_add(1));
        true
    }

    /// Forces a resend wakeup when an unacknowledged clip is queued (e.g., on phone unlock).
    pub fn retry_if_pending(&self) -> bool {
        let mut inner = self.inner.lock().unwrap();
        let Some(p) = inner.active_unacked(self.pending_ttl).cloned() else { return false; };
        inner.generation += 1;
        let next_gen = inner.generation;
        inner.pending = Some(PendingClip {
            gen: next_gen, text: p.text, created_at: p.created_at, acked: false, needs_unlock_refresh: false,
        });
        drop(inner);
        self.local_tx.send_modify(|v| *v = v.wrapping_add(1));
        true
    }

    /// Takes a clip ACKed while the keyguard was locked so Gboard receives it on unlock.
    pub fn take_unlock_refresh(&self) -> Option<String> {
        let mut inner = self.inner.lock().unwrap();
        inner.expire_if_needed(self.pending_ttl);
        let p = inner.pending.as_mut().filter(|p| p.acked && p.needs_unlock_refresh)?;
        p.needs_unlock_refresh = false;
        let text = p.text.clone();
        inner.echo.record_from_pc(compute_hash(&text));
        Some(text)
    }

    /// Returns the next unacknowledged clip whose generation differs from `last_attempted_gen`.
    pub fn next_to_send(&self, last_attempted_gen: u64) -> Option<(u64, String)> {
        let mut inner = self.inner.lock().unwrap();
        let p = inner.active_unacked(self.pending_ttl)?;
        (p.gen != last_attempted_gen).then(|| (p.gen, p.text.clone()))
    }

    /// Records outgoing sequence and marks hash to suppress reflection back from Android.
    pub fn mark_in_flight(&self, seq: u64, gen: u64, text: &str) {
        let mut inner = self.inner.lock().unwrap();
        inner.echo.record_from_pc(compute_hash(text));
        inner.in_flight = Some((seq, gen));
    }

    pub fn clear_in_flight(&self) {
        { self.inner.lock().unwrap().in_flight = None; }
        self.ack_tx.send_modify(|v| *v = v.wrapping_add(1));
    }

    pub fn reset_session(&self) {
        self.set_phone_locked(false);
        self.clear_in_flight();
    }

    /// Confirms delivery for `seq` and notes if the phone was locked when ACKed.
    pub fn confirm_ack(&self, seq: u64) {
        let mut inner = self.inner.lock().unwrap();
        let was_locked = inner.phone_locked;
        if let Some((_, gen)) = inner.in_flight.filter(|(s, _)| *s == seq) {
            inner.in_flight = None;
            if let Some(ref mut pending) = inner.pending.as_mut().filter(|p| p.gen == gen) {
                pending.acked = true;
                pending.needs_unlock_refresh = was_locked;
            }
        }
        drop(inner);
        self.ack_tx.send_modify(|v| *v = v.wrapping_add(1));
    }

    pub fn is_ack_resolved(&self, seq: u64) -> bool {
        self.inner.lock().unwrap().in_flight.map(|(s, _)| s != seq).unwrap_or(true)
    }

    /// Accepts a clip received from Android unless it echoes a recent PC push or rapid duplicate burst.
    pub fn accept_remote_clip(&self, text: &str) -> bool {
        if text.is_empty() { return false; }
        let hash = compute_hash(text);
        let now = Instant::now();
        let mut inner = self.inner.lock().unwrap();
        if inner.echo.is_echo_from_pc(hash) { return false; }
        if inner.last_remote.is_some_and(|(h, at)| h == hash && now.duration_since(at) < Duration::from_millis(250)) {
            return false;
        }
        inner.last_remote = Some((hash, now));
        inner.echo.record_from_phone(hash);
        if let Some(ref mut pending) = inner.pending { pending.needs_unlock_refresh = false; }
        true
    }
}

impl Default for ClipboardSyncState {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn submit_local_queues_until_matching_ack_arrives() {
        let state = ClipboardSyncState::new();
        assert!(state.submit_local("hello-screen-off"));
        let (gen, text) = state.next_to_send(0).unwrap();
        assert_eq!((gen, text.as_str()), (1, "hello-screen-off"));
        assert!(state.next_to_send(gen).is_none());

        state.mark_in_flight(7, gen, &text);
        assert!(!state.is_ack_resolved(7));
        state.confirm_ack(99);
        assert!(!state.is_ack_resolved(7));

        state.confirm_ack(7);
        assert!(state.is_ack_resolved(7));
        assert!(state.next_to_send(0).is_none());
    }

    #[tokio::test]
    async fn newer_local_copy_stays_unacked_when_older_ack_arrives() {
        let state = ClipboardSyncState::new();
        assert!(state.submit_local("first"));
        let (gen1, text1) = state.next_to_send(0).unwrap();
        state.mark_in_flight(1, gen1, &text1);

        assert!(state.submit_local("second"));
        state.confirm_ack(1);

        let (gen2, text2) = state.next_to_send(gen1).unwrap();
        assert_eq!((gen2, text2.as_str()), (2, "second"));
    }

    #[tokio::test]
    async fn phone_echo_is_rejected_without_clobbering_pending_local_clip() {
        let state = ClipboardSyncState::new();
        assert!(state.accept_remote_clip("from-phone"));
        assert!(!state.submit_local("from-phone"));
        assert!(state.next_to_send(0).is_none());

        assert!(state.submit_local("from-pc"));
        let (gen, text) = state.next_to_send(0).unwrap();
        state.mark_in_flight(1, gen, &text);
        assert!(!state.accept_remote_clip("from-pc"));
        assert!(state.submit_local("from-pc"));
    }

    #[tokio::test]
    async fn retry_if_pending_bumps_generation_for_active_session() {
        let state = ClipboardSyncState::new();
        assert!(state.submit_local("retry-me"));
        let (gen1, _) = state.next_to_send(0).unwrap();
        assert!(state.next_to_send(gen1).is_none());

        assert!(state.retry_if_pending());
        let (gen2, text2) = state.next_to_send(gen1).unwrap();
        assert_eq!((gen2, text2.as_str()), (2, "retry-me"));
    }

    #[tokio::test]
    async fn clip_acked_while_locked_emits_one_unlock_refresh_and_suppresses_echo() {
        let state = ClipboardSyncState::new();
        state.set_phone_locked(true);
        assert!(state.submit_local("gboard-locked-clip"));
        let (gen, text) = state.next_to_send(0).unwrap();
        state.mark_in_flight(1, gen, &text);
        state.confirm_ack(1);

        assert_eq!(state.take_unlock_refresh().as_deref(), Some("gboard-locked-clip"));
        assert!(state.take_unlock_refresh().is_none());
        assert!(!state.accept_remote_clip("gboard-locked-clip"));
    }

    #[tokio::test(start_paused = true)]
    async fn pending_clip_expires_after_configured_ttl() {
        let state = ClipboardSyncState::with_pending_ttl(Some(Duration::from_secs(60)));
        assert!(state.submit_local("stale-copy"));
        tokio::time::advance(Duration::from_secs(61)).await;
        assert!(state.next_to_send(0).is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn accept_remote_clip_suppresses_immediate_duplicate_burst_only() {
        let state = ClipboardSyncState::new();
        assert!(state.accept_remote_clip("phone-copy"));
        assert!(!state.accept_remote_clip("phone-copy"));
        tokio::time::advance(Duration::from_millis(300)).await;
        assert!(state.accept_remote_clip("phone-copy"));
    }
}
