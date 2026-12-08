use serde::{Deserialize, Serialize};

/// Determines teardown priority when a device session pauses or disconnects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
pub enum DisconnectTier {
    /// Time-critical host hardware/desktop releases (Input grabs, Camera, Audio, Keep-awake).
    /// Executed concurrently FIRST before slow OS teardown.
    Urgent = 0,
    /// Fast in-memory state resets and desktop UI alert cleanup.
    #[default]
    Normal = 1,
    /// Slow OS-level teardown (FUSE fusermount3 unmounts, remote storage server shutdown).
    DeferredTeardown = 2,
}

/// Reason a connected device session entered a paused state without tearing down deferred mounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PauseReason {
    WorkstationLocked,
    TransientLinkLoss,
}

/// Reason an active device session terminated completely.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisconnectReason {
    TransportClosed,
    HeartbeatTimeout,
    PauseGraceExpired,
    DaemonShutdown,
    DeviceSwitched,
}

/// Android-inspired connection lifecycle state for the active phone convergence session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SessionPhase {
    #[default]
    Disconnected,
    Connecting,
    Connected,
    Paused(PauseReason),
    Disconnecting(DisconnectReason),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnect_tiers_order_from_urgent_to_deferred() {
        assert!(DisconnectTier::Urgent < DisconnectTier::Normal);
        assert!(DisconnectTier::Normal < DisconnectTier::DeferredTeardown);
    }

    #[test]
    fn session_lifecycle_types_roundtrip_json() {
        let phase = SessionPhase::Paused(PauseReason::TransientLinkLoss);
        let raw = serde_json::to_string(&phase).unwrap();
        let decoded: SessionPhase = serde_json::from_str(&raw).unwrap();
        assert_eq!(decoded, phase);

        let reason = DisconnectReason::HeartbeatTimeout;
        let r_raw = serde_json::to_string(&reason).unwrap();
        assert_eq!(serde_json::from_str::<DisconnectReason>(&r_raw).unwrap(), reason);
    }
}
