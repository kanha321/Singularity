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
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kanhaji.singularity.feature.home.components.FeatureStatusPill
import com.kanhaji.singularity.feature.monitor.data.MonitorFormatters
import com.kanhaji.singularity.feature.monitor.model.FloatSeries
import com.kanhaji.singularity.feature.monitor.model.ProcessDetail
import com.kanhaji.singularity.feature.monitor.model.ProcessSample
import com.kanhaji.singularity.feature.monitor.model.ProcessSignal
import com.kanhaji.singularity.ui.feedback.rememberHapticClick

private val ProcessCardShape = RoundedCornerShape(16.dp)
private val StatusBoxShape = RoundedCornerShape(10.dp)
private val CmdlineShape = RoundedCornerShape(10.dp)
private val ActionButtonShape = RoundedCornerShape(10.dp)
private val ExpandAnim = expandVertically(tween(180, easing = FastOutSlowInEasing)) + fadeIn(tween(140))
private val CollapseAnim = shrinkVertically(tween(160, easing = FastOutSlowInEasing)) + fadeOut(tween(110))

@Composable
fun ExpandableProcessCard(
    process: ProcessSample,
    coreCount: Int,
    perCoreScale: Boolean,
    isExpanded: Boolean,
    detail: ProcessDetail?,
    cpuHistory: FloatSeries,
    onToggleExpand: (Int) -> Unit,
    onRequestSignal: (ProcessSample, ProcessSignal) -> Unit,
    modifier: Modifier = Modifier
) {
    val arrowRotation by animateFloatAsState(
        targetValue = if (isExpanded) 180f else 0f,
        animationSpec = tween(180, easing = FastOutSlowInEasing),
        label = "proc_arrow"
    )
    val displayedCpu = MonitorFormatters.displayCpuPercent(process.cpuPercent, coreCount, perCoreScale)
    val maxScale = if (perCoreScale) coreCount * 100f else 100f
    val highCpu = process.cpuPercent >= 25f

    val borderColor = when {
        process.isDead -> MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.25f)
        isExpanded -> MaterialTheme.colorScheme.primary.copy(alpha = 0.72f)
        highCpu -> MaterialTheme.colorScheme.primary.copy(alpha = 0.55f)
        else -> MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.35f)
    }
    val cardColor = if (isExpanded) {
        MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.18f)
    } else {
        MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.32f)
    }
    val stateColor = when (process.state) {
        "R" -> Color(0xFF4CAF50)
        "D" -> Color(0xFFFFB74D)
        "Z", "X" -> MaterialTheme.colorScheme.error
        "T", "t" -> MaterialTheme.colorScheme.tertiary
        else -> MaterialTheme.colorScheme.primary
    }

    val interactionSource = remember { MutableInteractionSource() }
    val stableToggleAction = remember(process.pid, onToggleExpand) { { onToggleExpand(process.pid) } }
    val toggleClick = rememberHapticClick(onClick = stableToggleAction)

    Box(
        modifier = modifier
            .fillMaxWidth()
            .then(if (process.isDead) Modifier.alpha(0.6f) else Modifier)
            .clip(ProcessCardShape)
            .background(cardColor)
            .border(if (isExpanded) 1.5.dp else 1.dp, borderColor, ProcessCardShape)
            .clickable(
                interactionSource = interactionSource,
                indication = null,
                onClick = toggleClick
            )
    ) {
        Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 11.dp)) {
            Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Box(
                    modifier = Modifier.size(36.dp).clip(StatusBoxShape)
                        .background(stateColor.copy(alpha = 0.12f))
                        .border(1.dp, stateColor.copy(alpha = 0.4f), StatusBoxShape),
                    contentAlignment = Alignment.Center
                ) {
                    Box(modifier = Modifier.size(8.dp).clip(CircleShape).background(stateColor))
                }
                Spacer(Modifier.width(10.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                        Text(
                            text = process.name.ifBlank { "pid-${process.pid}" },
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 14.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false)
                        )
                        if (process.childCount > 0) {
                            FeatureStatusPill(status = "+${process.childCount}", isHighlighted = true)
                        }
                        if (process.isDead) {
                            FeatureStatusPill(status = "Exited", isHighlighted = false, isAlert = true)
                        }
                    }
                    Text(
                        text = "PID ${process.pid} • ${process.user} • ${process.threads}T",
                        fontSize = 11.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                Spacer(Modifier.width(8.dp))
                Column(horizontalAlignment = Alignment.End) {
                    Text(
                        text = MonitorFormatters.formatCpuPercent(displayedCpu),
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        color = if (highCpu) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface
                    )
                    Text(
                        text = MonitorFormatters.formatBytes(process.rssBytes),
                        fontSize = 11.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
                Spacer(Modifier.width(8.dp))
                Icon(
                    imageVector = Icons.Outlined.KeyboardArrowDown,
                    contentDescription = if (isExpanded) "Collapse process details" else "Expand process details",
                    tint = if (isExpanded) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.size(22.dp).rotate(arrowRotation)
                )
            }

            Spacer(Modifier.height(7.dp))
            MonitorProgressBar(
                fraction = (displayedCpu / maxScale.coerceAtLeast(1f)).coerceIn(0f, 1f),
                barColor = if (process.cpuPercent >= 50f) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.primary,
                trackColor = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.5f),
                height = 3.dp,
                cornerRadius = 2.dp
            )

            AnimatedVisibility(visible = isExpanded, enter = ExpandAnim, exit = CollapseAnim) {
                ProcessExpandedPanel(
                    process = process,
                    detail = detail,
                    cpuHistory = cpuHistory,
                    onRequestSignal = onRequestSignal
                )
            }
        }
    }
}

@Composable
private fun ProcessExpandedPanel(
    process: ProcessSample,
    detail: ProcessDetail?,
    cpuHistory: FloatSeries,
    onRequestSignal: (ProcessSample, ProcessSignal) -> Unit
) {
    Column(modifier = Modifier.fillMaxWidth().padding(top = 10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.25f))

        Column(
            modifier = Modifier.fillMaxWidth().clip(CmdlineShape)
                .background(MaterialTheme.colorScheme.surface.copy(alpha = 0.45f))
                .border(1.dp, MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.3f), CmdlineShape)
                .padding(10.dp)
        ) {
            Text("COMMAND LINE", fontSize = 10.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary, letterSpacing = 0.6.sp)
            Spacer(Modifier.height(3.dp))
            Text(
                text = process.cmdline.ifBlank { process.name },
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace,
                color = MaterialTheme.colorScheme.onSurface,
                maxLines = 4,
                overflow = TextOverflow.Ellipsis
            )
        }

        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text("CPU TREND (0–100%)", fontSize = 10.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary, letterSpacing = 0.6.sp)
            if (cpuHistory.values.size >= 2) {
                MonitorSparkline(series = cpuHistory, lineColor = MaterialTheme.colorScheme.primary, height = 32.dp)
            } else {
                Box(modifier = Modifier.fillMaxWidth().height(32.dp), contentAlignment = Alignment.CenterStart) {
                    Text("Collecting 1s samples...", fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }

        DetailMetaRow(
            "State", detail?.statusLabel ?: MonitorFormatters.stateSummary(process.state),
            "Parent", detail?.parentName?.let { "$it (${process.ppid})" } ?: "PPID ${process.ppid}"
        )
        DetailMetaRow(
            "RSS Memory", "${MonitorFormatters.formatBytes(process.rssBytes)} (${process.ramPercent}%)",
            "PSS Memory", detail?.pssBytes?.let { MonitorFormatters.formatBytes(it) } ?: "N/A"
        )
        DetailMetaRow(
            "Disk Read", detail?.ioReadBytes?.let { MonitorFormatters.formatBytes(it) } ?: "N/A",
            "Disk Write", detail?.ioWriteBytes?.let { MonitorFormatters.formatBytes(it) } ?: "N/A"
        )
        DetailMetaRow(
            "Threads / Nice", "${process.threads} threads • Nice ${process.nice}",
            "Process Uptime", MonitorFormatters.formatUptime(process.uptimeSecs)
        )

        if (process.pid > 1 && !process.isDead) {
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                val pauseSig = if (process.state == "T" || process.state == "t") ProcessSignal.CONT else ProcessSignal.STOP
                val pauseText = if (pauseSig == ProcessSignal.CONT) "Resume" else "Freeze"
                OutlinedButton(
                    onClick = rememberHapticClick { onRequestSignal(process, pauseSig) },
                    modifier = Modifier.weight(1f),
                    shape = ActionButtonShape,
                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 6.dp)
                ) {
                    Text(pauseText, fontSize = 12.sp, maxLines = 1)
                }
                OutlinedButton(
                    onClick = rememberHapticClick { onRequestSignal(process, ProcessSignal.TERM) },
                    modifier = Modifier.weight(1f),
                    shape = ActionButtonShape,
                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 6.dp)
                ) {
                    Text("Terminate", fontSize = 12.sp, maxLines = 1)
                }
                OutlinedButton(
                    onClick = rememberHapticClick { onRequestSignal(process, ProcessSignal.KILL) },
                    modifier = Modifier.weight(1f),
                    shape = ActionButtonShape,
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.error.copy(alpha = 0.65f)),
                    colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.error),
                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 6.dp)
                ) {
                    Text("Kill -9", fontSize = 12.sp, maxLines = 1)
                }
            }
        }
    }
}

@Composable
private fun DetailMetaRow(k1: String, v1: String, k2: String, v2: String) {
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Column(modifier = Modifier.weight(1f)) {
            Text(k1, fontSize = 10.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(v1, fontSize = 12.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Column(modifier = Modifier.weight(1f)) {
            Text(k2, fontSize = 10.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(v2, fontSize = 12.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}
