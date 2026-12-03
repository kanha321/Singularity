package com.kanhaji.singularity.feature.terminal.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kanhaji.singularity.feature.home.components.FeatureStatusPill
import com.kanhaji.singularity.feature.terminal.model.TerminalConnectionState
import com.kanhaji.singularity.feature.terminal.model.TerminalTabUi
import com.kanhaji.singularity.feature.terminal.ui.view.ResolvedTerminalPalette
import com.kanhaji.singularity.ui.feedback.rememberHapticClick

private val TabShape = RoundedCornerShape(10.dp)

@Composable
fun TerminalTopBar(
    connectionState: TerminalConnectionState,
    resolvedPalette: ResolvedTerminalPalette,
    tabs: List<TerminalTabUi>,
    activeTabId: String?,
    showQuickCommands: Boolean,
    isKeyboardVisible: Boolean,
    onBack: () -> Unit,
    onSelectTab: (String) -> Unit,
    onCreateTab: () -> Unit,
    onRequestCloseTab: (TerminalTabUi) -> Unit,
    onToggleKeyboard: () -> Unit,
    onToggleQuickCommands: () -> Unit,
    onOpenSettings: () -> Unit,
    modifier: Modifier = Modifier
) {
    val backClick = rememberHapticClick(onClick = onBack)
    val kbdClick = rememberHapticClick(onClick = onToggleKeyboard)
    val cmdClick = rememberHapticClick(onClick = onToggleQuickCommands)
    val settingsClick = rememberHapticClick(onClick = onOpenSettings)
    val addTabClick = rememberHapticClick(onClick = onCreateTab)

    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(Color(resolvedPalette.topBarArgb))
            .statusBarsPadding()
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(48.dp)
                .padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                IconButton(onClick = backClick, modifier = Modifier.size(36.dp)) {
                    Icon(Icons.AutoMirrored.Outlined.ArrowBack, contentDescription = "Back")
                }
                Text(
                    text = "PC Terminal",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold,
                    color = MaterialTheme.colorScheme.onSurface
                )
                val (statusLabel, highlighted, alert) = when (connectionState) {
                    TerminalConnectionState.Connecting -> Triple("Syncing", true, false)
                    TerminalConnectionState.Connected -> Triple("Live", true, false)
                    is TerminalConnectionState.Error -> Triple("Offline", false, true)
                }
                FeatureStatusPill(status = statusLabel, isHighlighted = highlighted, isAlert = alert)
            }

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(2.dp)
            ) {
                IconButton(onClick = cmdClick, modifier = Modifier.size(36.dp)) {
                    Icon(
                        Icons.Outlined.Bolt,
                        contentDescription = "Quick commands",
                        tint = if (showQuickCommands) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(20.dp)
                    )
                }
                IconButton(onClick = kbdClick, modifier = Modifier.size(36.dp)) {
                    Icon(
                        Icons.Outlined.Keyboard,
                        contentDescription = "Toggle keyboard",
                        tint = if (isKeyboardVisible) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(20.dp)
                    )
                }
                IconButton(onClick = settingsClick, modifier = Modifier.size(36.dp)) {
                    Icon(
                        Icons.Outlined.Tune,
                        contentDescription = "Terminal & cursor settings",
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(20.dp)
                    )
                }
            }
        }

        if (tabs.isNotEmpty() || connectionState == TerminalConnectionState.Connected) {
            LazyRow(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp)
                    .padding(bottom = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                items(tabs, key = { it.id }) { tab ->
                    TerminalTabChip(
                        tab = tab,
                        isSelected = tab.id == activeTabId,
                        onSelect = { onSelectTab(tab.id) },
                        onClose = { onRequestCloseTab(tab) }
                    )
                }
                item(key = "new_tab_btn") {
                    Surface(
                        onClick = addTabClick,
                        shape = CircleShape,
                        color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.25f),
                        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.35f)),
                        modifier = Modifier.size(30.dp)
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                Icons.Outlined.Add,
                                contentDescription = "New shell tab",
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.size(16.dp)
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun TerminalTabChip(
    tab: TerminalTabUi,
    isSelected: Boolean,
    onSelect: () -> Unit,
    onClose: () -> Unit
) {
    val selectClick = rememberHapticClick(onClick = onSelect)
    val closeClick = rememberHapticClick(onClick = onClose)
    val borderColor = if (isSelected) {
        MaterialTheme.colorScheme.primary.copy(alpha = 0.72f)
    } else {
        MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.32f)
    }
    val bgColor = if (isSelected) {
        MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.26f)
    } else {
        MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.16f)
    }

    Surface(
        onClick = selectClick,
        shape = TabShape,
        color = bgColor,
        border = BorderStroke(1.dp, borderColor)
    ) {
        Row(
            modifier = Modifier
                .height(30.dp)
                .padding(start = 10.dp, end = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Box(
                modifier = Modifier
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(
                        if (tab.isRunning) Color(0xFF4ADE80)
                        else MaterialTheme.colorScheme.error
                    )
            )
            Text(
                text = tab.title,
                fontSize = 12.sp,
                fontWeight = if (isSelected) FontWeight.SemiBold else FontWeight.Normal,
                color = if (isSelected) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.widthIn(max = 120.dp)
            )
            IconButton(onClick = closeClick, modifier = Modifier.size(22.dp)) {
                Icon(
                    Icons.Outlined.Close,
                    contentDescription = "Close ${tab.title}",
                    modifier = Modifier.size(13.dp),
                    tint = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }
    }
}
