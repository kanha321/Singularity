package com.kanhaji.singularity.feature.terminal.ui.cursor

import com.google.common.truth.Truth.assertThat
import com.kanhaji.singularity.feature.terminal.model.NeovideCursorConfig
import org.junit.Test

class NeovideCursorAnimatorTest {

    @Test
    fun updateDestination_onLongJump_stretchesLeadingAheadOfTrailingForSmear() {
        val animator = NeovideCursorAnimator()
        val cfg = NeovideCursorConfig(enabled = true, animationLengthSecs = 0.20f, trailSize = 0.80f)

        animator.updateDestination(cellLeft = 0f, cellTop = 0f, cellWidth = 10f, cellHeight = 20f, config = cfg)
        assertThat(animator.isActive()).isFalse()

        // Jump right by 10 columns
        animator.updateDestination(cellLeft = 100f, cellTop = 0f, cellWidth = 10f, cellHeight = 20f, config = cfg)
        assertThat(animator.isActive()).isTrue()

        // Step 2 frames (~32ms)
        animator.step(0.016f, cfg)
        animator.step(0.016f, cfg)

        // pts order: [0,1]=TL, [2,3]=TR, [4,5]=BR, [6,7]=BL
        val pts = animator.cornerQuadPoints()
        val trailingWidth = pts[2] - pts[0]
        // Leading right edge moves faster than trailing left edge during jump -> width > 10f
        assertThat(trailingWidth).isGreaterThan(10.5f)
    }

    @Test
    fun step_afterEnoughTime_settlesSpringsCompletelyToIdle() {
        val animator = NeovideCursorAnimator()
        val cfg = NeovideCursorConfig(enabled = true, animationLengthSecs = 0.10f)

        animator.updateDestination(0f, 0f, 10f, 20f, cfg)
        animator.updateDestination(80f, 40f, 10f, 20f, cfg)

        var active = true
        repeat(60) {
            active = animator.step(0.016f, cfg)
        }
        assertThat(active).isFalse()
        assertThat(animator.isActive()).isFalse()

        val pts = animator.cornerQuadPoints()
        assertThat(pts[0]).isWithin(0.05f).of(80f)
        assertThat(pts[1]).isWithin(0.05f).of(40f)
        assertThat(pts[4]).isWithin(0.05f).of(90f)
        assertThat(pts[5]).isWithin(0.05f).of(60f)
    }

    @Test
    fun onTopRowChanged_whenSmoothScrollEnabled_producesDecayOffsetAndResetsOnDisable() {
        val animator = NeovideCursorAnimator()
        assertThat(animator.onTopRowChanged(0, 24f, smoothScroll = true)).isEqualTo(0f)

        val offsetAfterScroll = animator.onTopRowChanged(2, 24f, smoothScroll = true)
        assertThat(offsetAfterScroll).isWithin(0.01f).of(48f)
        assertThat(animator.isActive()).isTrue()

        val disabledOffset = animator.onTopRowChanged(5, 24f, smoothScroll = false)
        assertThat(disabledOffset).isEqualTo(0f)
    }
}
