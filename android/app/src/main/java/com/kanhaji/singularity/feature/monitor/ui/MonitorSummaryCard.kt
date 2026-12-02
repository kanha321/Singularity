package com.kanhaji.singularity.feature.monitor.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material.icons.outlined.Memory
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kanhaji.core.designsystem.cards.SurfaceCard
import com.kanhaji.singularity.feature.home.components.FeatureStatusPill
import com.kanhaji.singularity.feature.monitor.data.MonitorFormatters
import com.kanhaji.singularity.feature.monitor.model.FloatSeries
import com.kanhaji.singularity.feature.monitor.model.MonitorUiOptions
import com.kanhaji.singularity.feature.monitor.model.SystemMonitorSnapshot

private val IconBoxShape = RoundedCornerShape(12.dp)
private val SparklineShape = RoundedCornerShape(12.dp)
private val ExpandAnim = expandVertically(tween(180, easing = FastOutSlowInEasing)) + fadeIn(tween(140))
private val CollapseAnim = shrinkVertically(tween(160, easing = FastOutSlowInEasing)) + fadeOut(tween(110))

@Composable
fun MonitorSummaryCard(
    snapshot: SystemMonitorSnapshot,
    cpuHistory: FloatSeries,
    ramHistory: FloatSeries,
    options: MonitorUiOptions,
    onTogglePerCore: (Boolean) -> Unit,
    onToggleKernelThreads: (Boolean) -> Unit,
    modifier: Modifier = Modifier
) {
    var expanded by remember { mutableStateOf(false) }
    val arrowRotation by animateFloatAsState(
        targetValue = if (expanded) 180f else 0f,
        animationSpec = tween(180, easing = FastOutSlowInEasing),
        label = "summary_arrow"
    )
    val borderColor = MaterialTheme.colorScheme.primary.copy(alpha = if (expanded) 0.72f else 0.50f)
    val bgColor = if (expanded) {
        MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.16f)
    } else {
        MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.35f)
    }

    val displayedHostCpu = MonitorFormatters.displayCpuPercent(
        snapshot.totalCpuPercent, snapshot.coreCount, options.perCoreScale
    )
    val maxCpuScale = if (options.perCoreScale) snapshot.coreCount * 100f else 100f

    SurfaceCard(
        onClick = { expanded = !expanded },
        cornerRadius = 18.dp,
        elevation = 0.dp,
        color = bgColor,
        borderWidth = 1.dp,
        borderColor = borderColor,
        modifier = modifier.fillMaxWidth()
    ) {
        Column(modifier = Modifier.fillMaxWidth().padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Box(
                    modifier = Modifier.size(40.dp).clip(IconBoxShape)
                        .background(MaterialTheme.colorScheme.primary.copy(alpha = 0.14f))
                        .border(BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.45f)), IconBoxShape),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(Icons.Outlined.Memory, null, Modifier.size(22.dp), tint = MaterialTheme.colorScheme.primary)
                }
                Spacer(Modifier.width(12.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text(snapshot.hostname, fontWeight = FontWeight.SemiBold, fontSize = 15.sp, color = MaterialTheme.colorScheme.onSurface)
                        FeatureStatusPill(status = if (options.isPaused) "Paused" else "1s Live", isHighlighted = !options.isPaused)
                    }
                    Text(
                        text = "Up ${MonitorFormatters.formatUptime(snapshot.uptimeSecs)} • ${snapshot.processCount} procs • ${snapshot.coreCount} cores",
                        fontSize = 11.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
                Icon(
                    imageVector = Icons.Outlined.KeyboardArrowDown,
                    contentDescription = if (expanded) "Collapse host details" else "Expand host details",
                    tint = MaterialTheme.colorScheme.primary,
                    modifier = Modifier.size(22.dp).rotate(arrowRotation)
                )
            }

            MetricBarRow(
                label = if (options.perCoreScale) "Total CPU (Per-Core Scale)" else "Total CPU",
                valueText = MonitorFormatters.formatCpuPercent(displayedHostCpu),
                fraction = (displayedHostCpu / maxCpuScale.coerceAtLeast(1f)).coerceIn(0f, 1f),
                barColor = if (snapshot.totalCpuPercent >= 85f) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.primary
            )
            MetricBarRow(
                label = "Memory (${MonitorFormatters.formatBytes(snapshot.usedRamBytes)} / ${MonitorFormatters.formatBytes(snapshot.totalRamBytes)})",
                valueText = "${(snapshot.ramUsageFraction * 100f).toInt()}%",
                fraction = snapshot.ramUsageFraction,
                barColor = MaterialTheme.colorScheme.tertiary
            )

            AnimatedVisibility(visible = expanded, enter = ExpandAnim, exit = CollapseAnim) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.padding(top = 4.dp)) {
                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.25f))
                    if (snapshot.totalSwapBytes > 0L) {
                        MetricBarRow(
                            label = "Swap (${MonitorFormatters.formatBytes(snapshot.usedSwapBytes)} / ${MonitorFormatters.formatBytes(snapshot.totalSwapBytes)})",
                            valueText = "${(snapshot.swapUsageFraction * 100f).toInt()}%",
                            fraction = snapshot.swapUsageFraction,
                            barColor = MaterialTheme.colorScheme.secondary
                        )
                    }
                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        SparklineBox("CPU History", "${snapshot.totalCpuPercent.toInt()}%", cpuHistory, MaterialTheme.colorScheme.primary, Modifier.weight(1f))
                        SparklineBox("RAM History", "${(snapshot.ramUsageFraction * 100f).toInt()}%", ramHistory, MaterialTheme.colorScheme.tertiary, Modifier.weight(1f))
                    }
                    if (snapshot.cores.isNotEmpty()) {
                        Text("PER-CORE UTILIZATION", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary, fontWeight = FontWeight.Bold, letterSpacing = 0.8.sp)
                        snapshot.cores.chunked(2).forEach { pair ->
                            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                pair.forEach { core ->
                                    CoreMiniBar(core.coreId, core.usagePercent, Modifier.weight(1f))
                                }
                                if (pair.size == 1) Spacer(Modifier.weight(1f))
                            }
                        }
                    }
                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text("Per-Core CPU Scale (×${snapshot.coreCount})", fontSize = 13.sp, fontWeight = FontWeight.Medium)
                            Text("Default is 0–100% of total CPU", fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        Switch(checked = options.perCoreScale, onCheckedChange = onTogglePerCore)
                    }
                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text("Show Kernel Threads", fontSize = 13.sp, fontWeight = FontWeight.Medium)
                            Text("Include kworker / kthreadd tasks", fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        Switch(checked = options.showKernelThreads, onCheckedChange = onToggleKernelThreads)
                    }
                }
            }
        }
    }
}

@Composable
private fun MetricBarRow(label: String, valueText: String, fraction: Float, barColor: Color) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(label, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(valueText, fontSize = 12.sp, fontWeight = FontWeight.Bold, color = barColor)
        }
        MonitorProgressBar(
            fraction = fraction,
            barColor = barColor,
            trackColor = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.7f),
            height = 6.dp,
            cornerRadius = 4.dp
        )
    }
}

@Composable
private fun SparklineBox(title: String, badge: String, history: FloatSeries, tint: Color, modifier: Modifier) {
    Column(
        modifier = modifier.clip(SparklineShape)
            .border(BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.3f)), SparklineShape)
            .padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(title, fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(badge, fontSize = 11.sp, fontWeight = FontWeight.SemiBold, color = tint)
        }
        MonitorSparkline(series = history, lineColor = tint, height = 30.dp)
    }
}

@Composable
private fun CoreMiniBar(coreId: Int, usage: Float, modifier: Modifier) {
    Row(modifier = modifier, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Text("C$coreId", fontSize = 10.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.width(24.dp))
        MonitorProgressBar(
            fraction = (usage / 100f).coerceIn(0f, 1f),
            barColor = if (usage >= 85f) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.primary,
            trackColor = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.6f),
            height = 4.dp,
            cornerRadius = 3.dp,
            modifier = Modifier.weight(1f)
        )
        Text("${usage.toInt()}%", fontSize = 10.sp, fontWeight = FontWeight.Medium, modifier = Modifier.width(30.dp))
    }
}
