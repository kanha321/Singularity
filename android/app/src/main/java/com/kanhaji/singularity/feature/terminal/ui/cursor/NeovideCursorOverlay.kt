package com.kanhaji.singularity.feature.terminal.ui.cursor

import android.graphics.BlurMaskFilter
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.view.Choreographer
import com.kanhaji.singularity.feature.terminal.model.NeovideCursorConfig
import com.kanhaji.singularity.feature.terminal.model.TerminalCursorShape
import com.termux.terminal.TerminalEmulator
import com.termux.terminal.TextStyle
import com.termux.view.TerminalRenderer
import com.termux.view.TerminalView
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min

/**
 * VSync-driven Neovide smear cursor and smooth-scroll pixel offset drawer attached to [TerminalView].
 * Draws a crisp solid cursor quad (with inverse foreground glyphs clipped inside block cursors)
 * and uses 0.00% CPU once spring displacement settles.
 */
class NeovideCursorOverlay(
    private val view: TerminalView,
    initialConfig: NeovideCursorConfig
) : TerminalView.CursorOverlayDrawer {

    private val animator = NeovideCursorAnimator()
    private val path = Path()
    private val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val glowPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
        maskFilter = BlurMaskFilter(10f, BlurMaskFilter.Blur.OUTER)
    }
    private val inverseTextPaint = Paint(Paint.ANTI_ALIAS_FLAG)

    private var config: NeovideCursorConfig = initialConfig
    private var inverseTextArgbOverride: Int? = null
    private var lastFrameNanos: Long = 0L
    private var frameScheduled: Boolean = false
    private var detached: Boolean = false

    private val frameCallback = object : Choreographer.FrameCallback {
        override fun doFrame(frameTimeNanos: Long) {
            frameScheduled = false
            if (detached) return

            val dt = if (lastFrameNanos == 0L) {
                1f / 60f
            } else {
                ((frameTimeNanos - lastFrameNanos) / 1_000_000_000f).coerceIn(0.001f, 0.05f)
            }
            lastFrameNanos = frameTimeNanos

            val active = animator.step(dt, config)
            view.invalidate()
            if (active && !detached) {
                frameScheduled = true
                Choreographer.getInstance().postFrameCallback(this)
            } else {
                lastFrameNanos = 0L
            }
        }
    }

    fun updateConfig(newConfig: NeovideCursorConfig) {
        if (config == newConfig) return
        config = newConfig
        scheduleNextFrame()
        view.invalidate()
    }

    fun setInverseTextColorArgb(argb: Int?) {
        if (inverseTextArgbOverride == argb) return
        inverseTextArgbOverride = argb
        view.invalidate()
    }

    fun triggerUpdate() {
        scheduleNextFrame()
    }

    fun detach() {
        detached = true
        frameScheduled = false
        Choreographer.getInstance().removeFrameCallback(frameCallback)
    }

    override fun getPixelScrollOffsetY(currentTopRow: Int): Float {
        val lineSpacing = view.renderer?.fontLineSpacing?.toFloat() ?: 0f
        if (lineSpacing <= 0f) return 0f
        val offset = animator.onTopRowChanged(currentTopRow, lineSpacing, config.smoothScroll)
        if (animator.isActive()) scheduleNextFrame()
        return offset
    }

    override fun onDrawCursorOverlay(
        canvas: Canvas,
        emulator: TerminalEmulator,
        renderer: TerminalRenderer,
        topRow: Int,
        hasFocus: Boolean
    ) {
        if (!emulator.shouldCursorBeVisible()) return

        val cursorRow = emulator.cursorRow
        val cursorCol = emulator.cursorCol
        val effectiveConfig = resolveEffectiveConfig(emulator)

        val cellWidth = renderer.fontWidth.coerceAtLeast(1f)
        val cellHeight = renderer.fontLineSpacing.toFloat().coerceAtLeast(1f)
        val cellLeft = cursorCol * cellWidth
        val cellBottom = (renderer.fontLineSpacingAndAscent + (cursorRow - topRow + 1) * renderer.fontLineSpacing).toFloat()
        val cellTop = cellBottom - cellHeight

        animator.updateDestination(cellLeft, cellTop, cellWidth, cellHeight, effectiveConfig)
        if (!effectiveConfig.enabled) {
            animator.step(1f, effectiveConfig)
        } else if (animator.isActive()) {
            scheduleNextFrame()
        }

        if (cursorRow < topRow || cursorRow >= topRow + emulator.mRows) return

        val pts = animator.cornerQuadPoints()
        path.reset()
        path.moveTo(pts[0], pts[1])
        path.lineTo(pts[2], pts[3])
        path.lineTo(pts[4], pts[5])
        path.lineTo(pts[6], pts[7])
        path.close()

        val palette = emulator.mColors.mCurrentColors
        val cursorColor = palette[TextStyle.COLOR_INDEX_CURSOR]

        if (effectiveConfig.glowEnabled && hasFocus) {
            glowPaint.color = withAlpha(cursorColor, 85)
            canvas.drawPath(path, glowPaint)
        }

        fillPaint.color = withAlpha(cursorColor, if (hasFocus) 250 else 210)
        canvas.drawPath(path, fillPaint)

        if (effectiveConfig.shape == TerminalCursorShape.BLOCK) {
            drawInverseGlyphsInsideCursor(canvas, emulator, renderer, topRow, pts, palette)
        }
    }

    private fun drawInverseGlyphsInsideCursor(
        canvas: Canvas,
        emulator: TerminalEmulator,
        renderer: TerminalRenderer,
        topRow: Int,
        pts: FloatArray,
        palette: IntArray
    ) {
        val minX = min(min(pts[0], pts[2]), min(pts[4], pts[6]))
        val maxX = max(max(pts[0], pts[2]), max(pts[4], pts[6]))
        val minY = min(min(pts[1], pts[3]), min(pts[5], pts[7]))
        val maxY = max(max(pts[1], pts[3]), max(pts[5], pts[7]))

        val cellW = renderer.fontWidth.coerceAtLeast(1f)
        val cellH = renderer.fontLineSpacing.toFloat().coerceAtLeast(1f)
        val startCol = floor((minX / cellW).toDouble()).toInt().coerceIn(0, emulator.mColumns - 1)
        val endCol = ceil((maxX / cellW).toDouble()).toInt().coerceIn(startCol, emulator.mColumns - 1)

        val topOriginY = renderer.fontLineSpacingAndAscent.toFloat()
        val firstRow = topRow + floor(((minY - topOriginY) / cellH).toDouble()).toInt()
        val lastRow = topRow + floor(((maxY - topOriginY) / cellH).toDouble()).toInt()
        val clampedStartRow = firstRow.coerceIn(topRow, topRow + emulator.mRows - 1)
        val clampedEndRow = lastRow.coerceIn(clampedStartRow, topRow + emulator.mRows - 1)

        val bgColor = inverseTextArgbOverride ?: palette[TextStyle.COLOR_INDEX_BACKGROUND]
        inverseTextPaint.typeface = renderer.typeface
        inverseTextPaint.textSize = renderer.textSize.toFloat()
        inverseTextPaint.color = bgColor

        val screen = emulator.screen
        canvas.save()
        canvas.clipPath(path)
        for (row in clampedStartRow..clampedEndRow) {
            val lineObj = screen.allocateFullLineIfNecessary(screen.externalToInternalRow(row))
            val text = lineObj.mText
            val baselineY = ((row - topRow + 1) * renderer.fontLineSpacing).toFloat()
            val spaceUsed = lineObj.spaceUsed

            for (col in startCol..endCol) {
                val style = lineObj.getStyle(col)
                if (TextStyle.isTerminalBitmap(style)) continue
                val startIdx = lineObj.findStartOfColumn(col)
                val endIdx = lineObj.findStartOfColumn(col + 1).coerceAtMost(spaceUsed)
                if (startIdx >= endIdx || startIdx >= spaceUsed) continue
                if (endIdx - startIdx == 1 && text[startIdx] == ' ') continue

                val effect = TextStyle.decodeEffect(style)
                if ((effect and TextStyle.CHARACTER_ATTRIBUTE_INVISIBLE) != 0) continue
                inverseTextPaint.isFakeBoldText =
                    (effect and (TextStyle.CHARACTER_ATTRIBUTE_BOLD or TextStyle.CHARACTER_ATTRIBUTE_BLINK)) != 0
                inverseTextPaint.textSkewX =
                    if ((effect and TextStyle.CHARACTER_ATTRIBUTE_ITALIC) != 0) -0.35f else 0f

                val left = col * cellW
                canvas.drawTextRun(
                    text,
                    startIdx,
                    endIdx - startIdx,
                    startIdx,
                    endIdx - startIdx,
                    left,
                    baselineY,
                    false,
                    inverseTextPaint
                )
            }
        }
        canvas.restore()
    }

    private fun resolveEffectiveConfig(emulator: TerminalEmulator): NeovideCursorConfig {
        if (!config.followTuiShape) return config
        val tuiShape = when (emulator.cursorStyle) {
            TerminalEmulator.TERMINAL_CURSOR_STYLE_UNDERLINE -> TerminalCursorShape.UNDERLINE
            TerminalEmulator.TERMINAL_CURSOR_STYLE_BAR -> TerminalCursorShape.BAR
            else -> TerminalCursorShape.BLOCK
        }
        return if (tuiShape == config.shape) config else config.copy(shape = tuiShape)
    }

    private fun withAlpha(color: Int, alpha: Int): Int =
        Color.argb(alpha.coerceIn(0, 255), Color.red(color), Color.green(color), Color.blue(color))

    private fun scheduleNextFrame() {
        if (detached || frameScheduled) return
        frameScheduled = true
        Choreographer.getInstance().postFrameCallback(frameCallback)
    }
}
