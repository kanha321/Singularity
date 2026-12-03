package com.kanhaji.singularity.feature.terminal.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kanhaji.singularity.feature.terminal.data.TerminalPreferencesStore
import com.kanhaji.singularity.feature.terminal.model.NeovideCursorConfig
import com.kanhaji.singularity.feature.terminal.model.TerminalCursorShape
import com.kanhaji.singularity.feature.terminal.model.TerminalPalettePreset
import com.kanhaji.singularity.feature.terminal.ui.view.TerminalKeyMapper
import com.kanhaji.singularity.ui.components.IconButton
import com.kanhaji.singularity.ui.feedback.rememberHapticClick
import kotlin.math.abs
import kotlin.math.roundToInt

private val ChipShape = RoundedCornerShape(12.dp)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TerminalSettingsSheet(
    palettePreset: TerminalPalettePreset,
    fontSizeSp: Float,
    cursorConfig: NeovideCursorConfig,
    onSelectPalette: (TerminalPalettePreset) -> Unit,
    onFontSizeChange: (Float) -> Unit,
    onCursorConfigChange: ((NeovideCursorConfig) -> NeovideCursorConfig) -> Unit,
    onSelectShape: (TerminalCursorShape) -> Unit,
    onDismiss: () -> Unit
) {
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = MaterialTheme.colorScheme.surface,
        dragHandle = { BottomSheetDefaults.DragHandle() }
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Terminal & Neovide Motion", style = MaterialTheme.typography.titleLarge)
                IconButton(onClick = onDismiss) {
                    Icon(Icons.Outlined.Close, contentDescription = "Close settings")
                }
            }

            SectionLabel("Palette")
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                TerminalPalettePreset.entries.forEach { preset ->
                    val selected = preset == palettePreset
                    SelectableChip(
                        text = preset.label,
                        selected = selected,
                        onClick = rememberHapticClick { onSelectPalette(preset) },
                        modifier = Modifier.weight(1f)
                    )
                }
            }

            Column(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Font Size", fontSize = 14.sp, fontWeight = FontWeight.Medium)
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        if (abs(fontSizeSp - TerminalPreferencesStore.DEFAULT_FONT_SIZE_SP) > 0.1f) {
                            TextButton(
                                onClick = rememberHapticClick {
                                    onFontSizeChange(TerminalPreferencesStore.DEFAULT_FONT_SIZE_SP)
                                },
                                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)
                            ) {
                                Text("Reset", fontSize = 12.sp)
                            }
                        }
                        Text(
                            TerminalKeyMapper.formatFontSizeSp(fontSizeSp),
                            fontSize = 13.sp,
                            color = MaterialTheme.colorScheme.primary,
                            fontWeight = FontWeight.SemiBold
                        )
                    }
                }
                Slider(
                    value = fontSizeSp,
                    onValueChange = onFontSizeChange,
                    valueRange = TerminalPreferencesStore.MIN_FONT_SIZE_SP..TerminalPreferencesStore.MAX_FONT_SIZE_SP
                )
            }

            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.3f))
            SectionLabel("Neovide Spring Physics")

            SwitchSettingRow(
                title = "Spring Smear Cursor",
                subtitle = "Critically damped 4-corner smear motion",
                checked = cursorConfig.enabled,
                onCheckedChange = { checked -> onCursorConfigChange { it.copy(enabled = checked) } }
            )
            SwitchSettingRow(
                title = "Smooth Pixel Scroll",
                subtitle = "Fluid line-scroll deceleration",
                checked = cursorConfig.smoothScroll,
                onCheckedChange = { checked -> onCursorConfigChange { it.copy(smoothScroll = checked) } }
            )
            SwitchSettingRow(
                title = "Cursor Neon Glow",
                subtitle = "Outer halo & translucent legible block",
                checked = cursorConfig.glowEnabled,
                onCheckedChange = { checked -> onCursorConfigChange { it.copy(glowEnabled = checked) } }
            )
            SwitchSettingRow(
                title = "Auto-Morph Shape (TUI)",
                subtitle = "Match Neovim/zsh Block, Beam, Underline",
                checked = cursorConfig.followTuiShape,
                onCheckedChange = { checked -> onCursorConfigChange { it.copy(followTuiShape = checked) } }
            )

            if (!cursorConfig.followTuiShape) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    TerminalCursorShape.entries.forEach { shape ->
                        SelectableChip(
                            text = shape.label,
                            selected = cursorConfig.shape == shape,
                            onClick = rememberHapticClick { onSelectShape(shape) },
                            modifier = Modifier.weight(1f)
                        )
                    }
                }
            }

            SliderSettingRow(
                title = "Animation Speed",
                valueText = "${(cursorConfig.animationLengthSecs * 1000).roundToInt()} ms",
                value = cursorConfig.animationLengthSecs,
                range = 0.05f..0.28f,
                onValueChange = { v -> onCursorConfigChange { it.copy(animationLengthSecs = v) } }
            )
            SliderSettingRow(
                title = "Trail Smear Factor",
                valueText = "${(cursorConfig.trailSize * 100).roundToInt()}%",
                value = cursorConfig.trailSize,
                range = 0f..1f,
                onValueChange = { v -> onCursorConfigChange { it.copy(trailSize = v) } }
            )
        }
    }
}

@Composable
private fun SectionLabel(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.titleSmall,
        fontWeight = FontWeight.Bold,
        color = MaterialTheme.colorScheme.primary
    )
}

@Composable
private fun SelectableChip(
    text: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    Surface(
        onClick = onClick,
        shape = ChipShape,
        color = if (selected) MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.35f)
        else MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.25f),
        border = BorderStroke(
            1.dp,
            if (selected) MaterialTheme.colorScheme.primary.copy(alpha = 0.72f)
            else MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.4f)
        ),
        modifier = modifier
    ) {
        Box(modifier = Modifier.padding(vertical = 10.dp, horizontal = 8.dp), contentAlignment = Alignment.Center) {
            Text(
                text = text,
                fontSize = 12.sp,
                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                color = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface
            )
        }
    }
}

@Composable
private fun SwitchSettingRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
            Text(title, fontSize = 14.sp, fontWeight = FontWeight.Medium)
            Text(subtitle, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

@Composable
private fun SliderSettingRow(
    title: String,
    valueText: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    onValueChange: (Float) -> Unit
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(title, fontSize = 14.sp, fontWeight = FontWeight.Medium)
            Text(valueText, fontSize = 13.sp, color = MaterialTheme.colorScheme.primary, fontWeight = FontWeight.SemiBold)
        }
        Slider(value = value, onValueChange = onValueChange, valueRange = range)
    }
}
