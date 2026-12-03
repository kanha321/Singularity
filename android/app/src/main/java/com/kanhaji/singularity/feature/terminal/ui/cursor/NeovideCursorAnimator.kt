package com.kanhaji.singularity.feature.terminal.ui.cursor

import com.kanhaji.singularity.feature.terminal.model.NeovideCursorConfig
import com.kanhaji.singularity.feature.terminal.model.TerminalCursorShape
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.hypot
import kotlin.math.min

/**
 * Analytical critically damped PD spring ported from Neovide (`src/renderer/animation_utils.rs`).
 */
class CriticallyDampedSpring(
    var position: Float = 0f,
    var velocity: Float = 0f
) {
    fun isActive(): Boolean = abs(position) >= 0.01f || abs(velocity) >= 0.05f

    fun reset() {
        position = 0f
        velocity = 0f
    }

    fun update(dt: Float, animationLength: Float): Boolean {
        if (animationLength <= dt || animationLength <= 0.0001f) {
            reset()
            return false
        }
        if (abs(position) < 0.01f && abs(velocity) < 0.05f) {
            reset()
            return false
        }
        val omega = 4.0f / animationLength
        val a = position
        val b = position * omega + velocity
        val c = exp(-omega * dt)
        position = (a + b * dt) * c
        velocity = c * (-a * omega - b * dt * omega + b)
        if (abs(position) < 0.01f && abs(velocity) < 0.05f) {
            reset()
            return false
        }
        return true
    }
}

private class SpringCorner(
    val unitDirX: Float,
    val unitDirY: Float
) {
    var relX: Float = 0f
    var relY: Float = 0f
    var currentX: Float = 0f
    var currentY: Float = 0f
    var prevDestX: Float = 0f
    var prevDestY: Float = 0f
    var animLen: Float = 0f
    val animX = CriticallyDampedSpring()
    val animY = CriticallyDampedSpring()

    fun isActive(): Boolean = animX.isActive() || animY.isActive()

    fun setRelativeBounds(shape: TerminalCursorShape, cornerIdx: Int) {
        val sx = if (cornerIdx == 0 || cornerIdx == 3) -0.5f else 0.5f
        val sy = if (cornerIdx == 0 || cornerIdx == 1) -0.5f else 0.5f
        when (shape) {
            TerminalCursorShape.BLOCK -> { relX = sx; relY = sy }
            TerminalCursorShape.BAR -> {
                relX = if (cornerIdx == 0 || cornerIdx == 3) -0.5f else -0.5f + 0.16f
                relY = sy
            }
            TerminalCursorShape.UNDERLINE -> {
                relX = sx
                relY = if (cornerIdx == 0 || cornerIdx == 1) 0.5f - 0.18f else 0.5f
            }
        }
    }

    fun destX(centerX: Float, cellW: Float) = centerX + relX * cellW
    fun destY(centerY: Float, cellH: Float) = centerY + relY * cellH

    fun updateDestAndLength(
        centerX: Float,
        centerY: Float,
        cellW: Float,
        cellH: Float,
        config: NeovideCursorConfig,
        initialized: Boolean
    ) {
        val dxTarget = destX(centerX, cellW)
        val dyTarget = destY(centerY, cellH)
        if (!initialized) {
            currentX = dxTarget
            currentY = dyTarget
            prevDestX = dxTarget
            prevDestY = dyTarget
            animX.reset()
            animY.reset()
            return
        }
        if (abs(dxTarget - prevDestX) > 0.01f || abs(dyTarget - prevDestY) > 0.01f) {
            val jumpX = (dxTarget - prevDestX) / cellW.coerceAtLeast(1f)
            val jumpY = (dyTarget - prevDestY) / cellH.coerceAtLeast(1f)

            animLen = if (abs(jumpX) <= 2.05f && abs(jumpY) < 0.01f) {
                min(config.animationLengthSecs, config.shortAnimationLengthSecs)
            } else {
                val tx = dxTarget - prevDestX
                val ty = dyTarget - prevDestY
                val tLen = hypot(tx, ty).coerceAtLeast(0.001f)
                val dot = (tx / tLen) * unitDirX + (ty / tLen) * unitDirY
                val aligned = ((dot + 1f) * 0.5f).coerceIn(0f, 1f)
                val leading = config.animationLengthSecs * (1f - config.trailSize).coerceIn(0f, 1f)
                val trailing = config.animationLengthSecs
                trailing + (leading - trailing) * aligned
            }

            animX.position = dxTarget - currentX
            animY.position = dyTarget - currentY
            prevDestX = dxTarget
            prevDestY = dyTarget
        }
    }

    fun step(dt: Float, centerX: Float, centerY: Float, cellW: Float, cellH: Float, immediate: Boolean): Boolean {
        val targetX = destX(centerX, cellW)
        val targetY = destY(centerY, cellH)
        if (immediate) {
            animX.reset()
            animY.reset()
            currentX = targetX
            currentY = targetY
            return false
        }
        val activeX = animX.update(dt, animLen)
        val activeY = animY.update(dt, animLen)
        currentX = targetX - animX.position
        currentY = targetY - animY.position
        return activeX || activeY
    }
}

/**
 * Computes Neovide's 4-corner smear polygon & smooth scroll pixel offsets cleanly on host/UI.
 */
class NeovideCursorAnimator {
    private val corners = arrayOf(
        SpringCorner(-0.7071f, -0.7071f),
        SpringCorner(0.7071f, -0.7071f),
        SpringCorner(0.7071f, 0.7071f),
        SpringCorner(-0.7071f, 0.7071f)
    )
    private val scrollSpring = CriticallyDampedSpring()

    private var initialized = false
    private var lastTopRow = Int.MIN_VALUE
    private var targetCenterX = 0f
    private var targetCenterY = 0f
    private var cellW = 10f
    private var cellH = 20f
    private val points = FloatArray(8)

    fun onTopRowChanged(newTopRow: Int, lineHeightPx: Float, smoothScroll: Boolean): Float {
        if (lastTopRow == Int.MIN_VALUE || !smoothScroll) {
            lastTopRow = newTopRow
            scrollSpring.reset()
            return 0f
        }
        val deltaRows = newTopRow - lastTopRow
        if (deltaRows != 0) {
            lastTopRow = newTopRow
            val pxDelta = deltaRows * lineHeightPx
            scrollSpring.position += pxDelta
            shiftCornersY(-pxDelta)
        }
        return scrollSpring.position
    }

    private fun shiftCornersY(dy: Float) {
        if (!initialized || dy == 0f) return
        for (c in corners) {
            c.currentY += dy
            c.prevDestY += dy
        }
    }

    fun updateDestination(
        cellLeft: Float,
        cellTop: Float,
        cellWidth: Float,
        cellHeight: Float,
        config: NeovideCursorConfig
    ) {
        cellW = cellWidth.coerceAtLeast(1f)
        cellH = cellHeight.coerceAtLeast(1f)
        targetCenterX = cellLeft + cellW * 0.5f
        targetCenterY = cellTop + cellH * 0.5f

        for (i in 0..3) {
            corners[i].setRelativeBounds(config.shape, i)
            corners[i].updateDestAndLength(targetCenterX, targetCenterY, cellW, cellH, config, initialized)
        }
        initialized = true
    }

    fun step(dt: Float, config: NeovideCursorConfig): Boolean {
        val immediate = !config.enabled
        var active = if (config.smoothScroll) scrollSpring.update(dt, 0.11f) else {
            scrollSpring.reset(); false
        }
        for (c in corners) {
            if (c.step(dt, targetCenterX, targetCenterY, cellW, cellH, immediate)) {
                active = true
            }
        }
        return active
    }

    fun isActive(): Boolean = scrollSpring.isActive() || corners.any { it.isActive() }

    fun currentScrollOffsetY(): Float = scrollSpring.position

    fun cornerQuadPoints(): FloatArray {
        for (i in 0..3) {
            points[i * 2] = corners[i].currentX
            points[i * 2 + 1] = corners[i].currentY
        }
        return points
    }
}
