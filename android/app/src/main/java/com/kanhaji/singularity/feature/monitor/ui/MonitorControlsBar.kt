package com.kanhaji.singularity.feature.monitor.ui

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kanhaji.singularity.feature.monitor.model.MonitorSortField
import com.kanhaji.singularity.feature.monitor.model.MonitorSortOrder
import com.kanhaji.singularity.feature.monitor.model.MonitorUiOptions
import com.kanhaji.singularity.ui.feedback.rememberHapticClick

private val SearchFieldShape = RoundedCornerShape(14.dp)
private val FilterChipShape = RoundedCornerShape(12.dp)

@Composable
fun MonitorControlsBar(
    searchQuery: String,
    options: MonitorUiOptions,
    onSearchChange: (String) -> Unit,
    onSelectSort: (MonitorSortField) -> Unit,
    onToggleGroupApps: () -> Unit,
    onTogglePause: () -> Unit,
    modifier: Modifier = Modifier
) {
    val clearClick = rememberHapticClick { onSearchChange("") }

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        OutlinedTextField(
            value = searchQuery,
            onValueChange = onSearchChange,
            singleLine = true,
            placeholder = { Text("Filter processes, cmdline, user, PID...", fontSize = 13.sp) },
            leadingIcon = { Icon(Icons.Outlined.Search, null, Modifier.size(18.dp)) },
            trailingIcon = {
                if (searchQuery.isNotEmpty()) {
                    IconButton(onClick = clearClick) {
                        Icon(Icons.Outlined.Close, "Clear search", Modifier.size(18.dp))
                    }
                }
            },
            shape = SearchFieldShape,
            colors = OutlinedTextFieldDefaults.colors(
                focusedBorderColor = MaterialTheme.colorScheme.primary.copy(alpha = 0.7f),
                unfocusedBorderColor = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.4f),
                focusedContainerColor = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.25f),
                unfocusedContainerColor = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.2f)
            ),
            modifier = Modifier.fillMaxWidth()
        )

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            MonitorSortField.entries.forEach { field ->
                val active = options.sortField == field
                val sortAction = remember(field, onSelectSort) { { onSelectSort(field) } }
                FilterChip(
                    selected = active,
                    onClick = rememberHapticClick(onClick = sortAction),
                    label = { Text(field.label, fontSize = 12.sp) },
                    trailingIcon = if (active) {
                        {
                            Icon(
                                if (options.sortOrder == MonitorSortOrder.DESC) Icons.Outlined.ArrowDownward else Icons.Outlined.ArrowUpward,
                                null,
                                Modifier.size(14.dp)
                            )
                        }
                    } else null,
                    shape = FilterChipShape,
                    border = FilterChipDefaults.filterChipBorder(
                        enabled = true,
                        selected = active,
                        borderColor = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.35f),
                        selectedBorderColor = MaterialTheme.colorScheme.primary.copy(alpha = 0.7f)
                    )
                )
            }

            FilterChip(
                selected = options.groupByApp,
                onClick = rememberHapticClick(onClick = onToggleGroupApps),
                label = { Text("Group Apps", fontSize = 12.sp) },
                leadingIcon = { Icon(Icons.Outlined.AccountTree, null, Modifier.size(14.dp)) },
                shape = FilterChipShape
            )

            FilterChip(
                selected = options.isPaused,
                onClick = rememberHapticClick(onClick = onTogglePause),
                label = { Text(if (options.isPaused) "Resume" else "Pause 1s", fontSize = 12.sp) },
                leadingIcon = {
                    Icon(if (options.isPaused) Icons.Outlined.PlayArrow else Icons.Outlined.Pause, null, Modifier.size(14.dp))
                },
                shape = FilterChipShape,
                colors = if (options.isPaused) {
                    FilterChipDefaults.filterChipColors(selectedContainerColor = MaterialTheme.colorScheme.tertiaryContainer)
                } else {
                    FilterChipDefaults.filterChipColors()
                }
            )
        }
    }
}
