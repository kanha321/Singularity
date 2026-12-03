package com.kanhaji.singularity.feature.terminal.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kanhaji.singularity.feature.terminal.ui.view.ModifierKeyState
import com.kanhaji.singularity.feature.terminal.ui.view.ResolvedTerminalPalette
import com.kanhaji.singularity.feature.terminal.ui.view.TerminalExtraKey
import com.kanhaji.singularity.feature.terminal.ui.view.TerminalKeyMapper
import com.kanhaji.singularity.ui.feedback.rememberHapticClick

private val CoreKeyShape = RoundedCornerShape(7.dp)
private val UtilChipShape = RoundedCornerShape(7.dp)

@Composable
fun TerminalExtraKeysBar(
    resolvedPalette: ResolvedTerminalPalette,
    ctrlState: ModifierKeyState,
    altState: ModifierKeyState,
    showQuickCommands: Boolean,
    onExtraKey: (TerminalExtraKey) -> Unit,
    onQuickCommand: (String) -> Unit,
    onInterrupt: () -> Unit,
    onPaste: () -> Unit,
    modifier: Modifier = Modifier
) {
    val context = LocalContext.current
    val keyFontFamily = remember(context) { TerminalKeyMapper.loadTerminalFontFamily(context) }
    val interruptClick = rememberHapticClick(onClick = onInterrupt)
    val pasteClick = rememberHapticClick(onClick = onPaste)

    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(Color(resolvedPalette.dockArgb))
            .imePadding()
            .navigationBarsPadding()
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 6.dp, vertical = 6.dp),
            verticalArrangement = Arrangement.spacedBy(5.dp)
        ) {
            AnimatedVisibility(
                visible = showQuickCommands,
                enter = expandVertically() + fadeIn(),
                exit = shrinkVertically() + fadeOut()
            ) {
                LazyRow(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    items(TerminalKeyMapper.quickCommands, key = { it.label }) { cmd ->
                        val click = rememberHapticClick { onQuickCommand(cmd.commandWithNewline) }
                        Surface(
                            onClick = click,
                            shape = UtilChipShape,
                            color = MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.22f),
                            border = BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.42f))
                        ) {
                            Text(
                                text = cmd.label,
                                fontSize = 11.5.sp,
                                fontFamily = keyFontFamily,
                                fontWeight = FontWeight.Medium,
                                color = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp)
                            )
                        }
                    }
                }
            }

            LazyRow(
                horizontalArrangement = Arrangement.spacedBy(5.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                item(key = "ctrl_c_sig") {
                    UtilityKeyChip(
                        label = "^C",
                        bgColor = Color(resolvedPalette.keyBgArgb),
                        fontFamily = keyFontFamily,
                        onClick = interruptClick
                    )
                }
                item(key = "paste_btn") {
                    UtilityKeyChip(
                        label = "PASTE",
                        bgColor = Color(resolvedPalette.keyBgArgb),
                        fontFamily = keyFontFamily,
                        onClick = pasteClick
                    )
                }
                items(TerminalKeyMapper.secondaryKeysRow, key = { it.name }) { key ->
                    val click = rememberHapticClick { onExtraKey(key) }
                    UtilityKeyChip(
                        label = key.label,
                        bgColor = Color(resolvedPalette.keyBgArgb),
                        fontFamily = keyFontFamily,
                        onClick = click
                    )
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                TerminalKeyMapper.coreKeysRow.forEach { key ->
                    val modState = when (key) {
                        TerminalExtraKey.CTRL -> ctrlState
                        TerminalExtraKey.ALT -> altState
                        else -> ModifierKeyState.OFF
                    }
                    val click = rememberHapticClick { onExtraKey(key) }
                    CoreKeyButton(
                        label = key.label,
                        defaultBgColor = Color(resolvedPalette.keyBgArgb),
                        highlighted = modState != ModifierKeyState.OFF,
                        locked = modState == ModifierKeyState.LOCKED,
                        fontFamily = keyFontFamily,
                        onClick = click,
                        modifier = Modifier.weight(1f)
                    )
                }
            }
        }
    }
}

@Composable
private fun CoreKeyButton(
    label: String,
    defaultBgColor: Color,
    highlighted: Boolean,
    locked: Boolean,
    fontFamily: FontFamily,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val bgColor = when {
        locked -> MaterialTheme.colorScheme.primary.copy(alpha = 0.34f)
        highlighted -> MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.28f)
        else -> defaultBgColor
    }
    val borderColor = when {
        locked -> MaterialTheme.colorScheme.primary
        highlighted -> MaterialTheme.colorScheme.primary.copy(alpha = 0.7f)
        else -> MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.3f)
    }
    val textColor = if (highlighted || locked) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface

    Surface(
        onClick = onClick,
        shape = CoreKeyShape,
        color = bgColor,
        border = BorderStroke(1.dp, borderColor),
        modifier = modifier.height(36.dp)
    ) {
        Box(contentAlignment = Alignment.Center) {
            Text(
                text = label,
                fontSize = 11.sp,
                fontFamily = fontFamily,
                fontWeight = if (highlighted) FontWeight.Bold else FontWeight.Medium,
                color = textColor,
                maxLines = 1
            )
        }
    }
}

@Composable
private fun UtilityKeyChip(
    label: String,
    bgColor: Color,
    fontFamily: FontFamily,
    onClick: () -> Unit
) {
    Surface(
        onClick = onClick,
        shape = UtilChipShape,
        color = bgColor,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.34f)),
        modifier = Modifier.height(29.dp)
    ) {
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier.padding(horizontal = 9.dp)
        ) {
            Text(
                text = label,
                fontSize = 11.sp,
                fontFamily = fontFamily,
                fontWeight = FontWeight.Medium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1
            )
        }
    }
}
