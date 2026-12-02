package com.kanhaji.singularity.feature.monitor.ui

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kanhaji.singularity.feature.monitor.model.FloatSeries

private val ProgressBarAnimSpec = tween<Float>(durationMillis = 100, easing = FastOutSlowInEasing)

@Composable
fun MonitorProgressBar(
    fraction: Float,
    barColor: Color,
    trackColor: Color,
    height: Dp = 4.dp,
    cornerRadius: Dp = 2.dp,
    modifier: Modifier = Modifier
) {
    val targetFraction = fraction.coerceIn(0f, 1f)
    val animatedFraction = animateFloatAsState(
        targetValue = targetFraction,
        animationSpec = ProgressBarAnimSpec,
        label = "monitor_progress_bar"
    )
    Canvas(modifier = modifier.fillMaxWidth().height(height)) {
        val radius = CornerRadius(cornerRadius.toPx(), cornerRadius.toPx())
        drawRoundRect(color = trackColor, cornerRadius = radius)
        val fillWidth = size.width * animatedFraction.value
        if (fillWidth > 0.5f) {
            drawRoundRect(
                color = barColor,
                size = Size(fillWidth, size.height),
                cornerRadius = radius
            )
        }
    }
}

@Composable
fun MonitorSparkline(
    series: FloatSeries,
    maxValue: Float = 100f,
    lineColor: Color = MaterialTheme.colorScheme.primary,
    height: Dp = 36.dp,
    modifier: Modifier = Modifier
) {
    val values = series.values
    Spacer(
        modifier = modifier
            .fillMaxWidth()
            .height(height)
            .drawWithCache {
                if (values.size < 2) {
                    onDrawBehind {}
                } else {
                    val safeMax = maxValue.coerceAtLeast(1f)
                    val w = size.width
                    val h = size.height
                    val stepX = w / (values.size - 1).coerceAtLeast(1)

                    val linePath = Path()
                    val fillPath = Path()
                    values.forEachIndexed { idx, v ->
                        val x = idx * stepX
                        val norm = (v / safeMax).coerceIn(0f, 1f)
                        val y = h - (norm * (h - 4f)) - 2f
                        if (idx == 0) {
                            linePath.moveTo(x, y)
                            fillPath.moveTo(x, h)
                            fillPath.lineTo(x, y)
                        } else {
                            linePath.lineTo(x, y)
                            fillPath.lineTo(x, y)
                        }
                        if (idx == values.lastIndex) {
                            fillPath.lineTo(x, h)
                            fillPath.close()
                        }
                    }
                    val fillBrush = Brush.verticalGradient(
                        listOf(lineColor.copy(alpha = 0.28f), lineColor.copy(alpha = 0.02f))
                    )
                    val strokeStyle = Stroke(width = 3f, cap = StrokeCap.Round, join = StrokeJoin.Round)
                    val lastNorm = (values.last() / safeMax).coerceIn(0f, 1f)
                    val lastY = h - (lastNorm * (h - 4f)) - 2f

                    onDrawBehind {
                        drawPath(path = fillPath, brush = fillBrush)
                        drawPath(path = linePath, color = lineColor, style = strokeStyle)
                        drawCircle(color = lineColor, radius = 4.5f, center = Offset(w, lastY))
                    }
                }
            }
    )
}
