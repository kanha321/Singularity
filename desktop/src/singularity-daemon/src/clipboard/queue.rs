use std::time::Duration;
use tokio::time::Instant;
use super::echo::DirectionalEchoGuard;

pub const DEFAULT_PENDING_CLIP_TTL: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone)]
pub(super) struct PendingClip {
    pub gen: u64,
    pub text: String,
    pub created_at: Instant,
    pub acked: bool,
    pub needs_unlock_refresh: bool,
}

#[derive(Default)]
pub(super) struct SyncInner {
    pub generation: u64,
    pub phone_locked: bool,
    pub pending: Option<PendingClip>,
    pub in_flight: Option<(u64, u64)>,
    pub last_remote: Option<(u64, Instant)>,
    pub echo: DirectionalEchoGuard,
}

impl SyncInner {
    pub fn expire_if_needed(&mut self, ttl: Option<Duration>) {
        if let (Some(max_age), Some(p)) = (ttl, self.pending.as_ref()) {
            if Instant::now().saturating_duration_since(p.created_at) > max_age {
                self.pending = None;
            }
        }
    }

    pub fn active_unacked(&mut self, ttl: Option<Duration>) -> Option<&PendingClip> {
        self.expire_if_needed(ttl);
        self.pending.as_ref().filter(|p| !p.acked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn expire_if_needed_clears_only_after_ttl() {
        let mut inner = SyncInner {
            pending: Some(PendingClip {
                gen: 1, text: "abc".into(), created_at: Instant::now(), acked: false, needs_unlock_refresh: false,
            }),
            ..Default::default()
        };
        inner.expire_if_needed(Some(Duration::from_secs(10)));
        assert!(inner.pending.is_some());

        tokio::time::advance(Duration::from_secs(11)).await;
        assert!(inner.active_unacked(Some(Duration::from_secs(10))).is_none());
    }
}
