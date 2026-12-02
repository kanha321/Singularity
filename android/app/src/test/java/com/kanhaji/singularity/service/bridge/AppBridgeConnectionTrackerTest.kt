package com.kanhaji.singularity.service.bridge

import com.google.common.truth.Truth.assertThat
import org.junit.Test

class AppBridgeConnectionTrackerTest {

    @Test
    fun onStreamClosed_ephemeralBiometricStreamWhileLockSessionActive_doesNotDisconnect() {
        val tracker = StreamConnectionTracker()
        tracker.onStreamOpened() // persistent lock_watcher stream
        val lockPromoted = tracker.promoteToLockSession(false)

        tracker.onStreamOpened() // short-lived sudo/biometric authenticate stream
        val shouldDisconnect = tracker.onStreamClosed(wasLockSession = false)

        assertThat(lockPromoted).isTrue()
        assertThat(shouldDisconnect).isFalse()
        assertThat(tracker.activeTotalCount()).isEqualTo(1)
        assertThat(tracker.activeLockSessionCount()).isEqualTo(1)
    }

    @Test
    fun onStreamClosed_lastLockSession_triggersDisconnect() {
        val tracker = StreamConnectionTracker()
        tracker.onStreamOpened()
        val lockPromoted = tracker.promoteToLockSession(false)

        val shouldDisconnect = tracker.onStreamClosed(wasLockSession = lockPromoted)

        assertThat(shouldDisconnect).isTrue()
        assertThat(tracker.activeTotalCount()).isEqualTo(0)
        assertThat(tracker.activeLockSessionCount()).isEqualTo(0)
    }

    @Test
    fun onStreamClosed_overlappingLockReconnect_doesNotDisconnectNewSession() {
        val tracker = StreamConnectionTracker()
        tracker.onStreamOpened()
        val firstLock = tracker.promoteToLockSession(false)

        tracker.onStreamOpened()
        tracker.promoteToLockSession(false)

        val shouldDisconnect = tracker.onStreamClosed(wasLockSession = firstLock)

        assertThat(shouldDisconnect).isFalse()
        assertThat(tracker.activeLockSessionCount()).isEqualTo(1)
    }

    @Test
    fun onStreamClosed_standaloneRpcWithNoOtherConnections_triggersCleanup() {
        val tracker = StreamConnectionTracker()
        tracker.onStreamOpened()

        val shouldDisconnect = tracker.onStreamClosed(wasLockSession = false)

        assertThat(shouldDisconnect).isTrue()
        assertThat(tracker.activeTotalCount()).isEqualTo(0)
    }

    @Test
    fun promoteToLockSession_calledTwiceOnSameStream_countsOnce() {
        val tracker = StreamConnectionTracker()
        tracker.onStreamOpened()
        var promoted = false
        promoted = tracker.promoteToLockSession(promoted)
        promoted = tracker.promoteToLockSession(promoted)

        assertThat(promoted).isTrue()
        assertThat(tracker.activeLockSessionCount()).isEqualTo(1)
    }
}
