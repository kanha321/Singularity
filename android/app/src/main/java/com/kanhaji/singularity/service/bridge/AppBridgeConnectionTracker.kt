package com.kanhaji.singularity.service.bridge

import java.util.concurrent.atomic.AtomicInteger

/**
 * Tracks concurrent AppBridge sockets so short-lived RPC connections (like biometric
 * authentication prompts) do not tear down PC state or kill audio streaming while
 * the persistent lock_state session stream remains open.
 */
class StreamConnectionTracker {
    private val totalConnections = AtomicInteger(0)
    private val lockSessionConnections = AtomicInteger(0)

    fun onStreamOpened(): Int = totalConnections.incrementAndGet()

    fun promoteToLockSession(alreadyPromoted: Boolean): Boolean {
        if (!alreadyPromoted) {
            lockSessionConnections.incrementAndGet()
        }
        return true
    }

    fun activeTotalCount(): Int = totalConnections.get()
    fun activeLockSessionCount(): Int = lockSessionConnections.get()

    fun onStreamClosed(wasLockSession: Boolean): Boolean {
        val remainingTotal = totalConnections.updateAndGet { cur -> (cur - 1).coerceAtLeast(0) }
        val remainingLocks = if (wasLockSession) {
            lockSessionConnections.updateAndGet { cur -> (cur - 1).coerceAtLeast(0) }
        } else {
            lockSessionConnections.get()
        }
        return if (wasLockSession) {
            remainingLocks == 0
        } else {
            remainingTotal == 0 && remainingLocks == 0
        }
    }

    fun reset() {
        totalConnections.set(0)
        lockSessionConnections.set(0)
    }
}
