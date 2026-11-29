use std::time::Duration;
use singularity_core::features::clipboard::ring_buffer::DEFAULT_ECHO_TTL;
use singularity_core::features::clipboard::EchoRingBuffer;

/// Tracks clipboard hashes separately per transfer direction so repeated local copies
/// within the TTL window never suppress themselves.
#[derive(Debug, Clone)]
pub struct DirectionalEchoGuard {
    from_phone: EchoRingBuffer,
    from_pc: EchoRingBuffer,
}

impl DirectionalEchoGuard {
    pub fn new(ttl: Duration) -> Self {
        Self {
            from_phone: EchoRingBuffer::new(ttl),
            from_pc: EchoRingBuffer::new(ttl),
        }
    }

    pub fn record_from_phone(&mut self, hash: u64) {
        self.from_phone.record(hash);
    }

    pub fn is_echo_from_phone(&self, hash: u64) -> bool {
        self.from_phone.is_echo(hash)
    }

    pub fn record_from_pc(&mut self, hash: u64) {
        self.from_pc.record(hash);
    }

    pub fn is_echo_from_pc(&self, hash: u64) -> bool {
        self.from_pc.is_echo(hash)
    }
}

impl Default for DirectionalEchoGuard {
    fn default() -> Self {
        Self::new(DEFAULT_ECHO_TTL)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_keeps_directions_isolated_for_same_hash() {
        let mut guard = DirectionalEchoGuard::default();
        let hash = 0xDEAD_BEEF_1234_5678;

        guard.record_from_pc(hash);
        assert!(guard.is_echo_from_pc(hash));
        assert!(!guard.is_echo_from_phone(hash));

        guard.record_from_phone(42);
        assert!(guard.is_echo_from_phone(42));
        assert!(!guard.is_echo_from_pc(42));
    }

    #[test]
    fn guard_respects_custom_zero_ttl_expiration() {
        let mut guard = DirectionalEchoGuard::new(Duration::ZERO);
        guard.record_from_pc(777);
        std::thread::sleep(Duration::from_millis(2));
        assert!(!guard.is_echo_from_pc(777));
    }
}
