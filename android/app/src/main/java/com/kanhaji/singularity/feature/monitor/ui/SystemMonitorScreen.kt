package com.kanhaji.singularity.feature.monitor.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Pause
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material.icons.outlined.WarningAmber
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kanhaji.core.designsystem.cards.SurfaceCard
import com.kanhaji.core.navigation.navigator.LocalNavigator
import com.kanhaji.core.shell.state.rememberCollapsingTopBarState
import com.kanhaji.core.shell.ui.ScreenScaffold
import com.kanhaji.core.shell.ui.SmoothCollapsingTopBar
import com.kanhaji.core.shell.ui.rememberCollapsingTopBarConnection
import com.kanhaji.singularity.feature.home.components.FeatureStatusPill
import com.kanhaji.singularity.feature.monitor.model.*
import com.kanhaji.singularity.feature.monitor.viewmodel.SystemMonitorViewModel
import com.kanhaji.singularity.ui.components.AppSnackbar
import com.kanhaji.singularity.ui.components.SingularityConfirmDialog
import com.kanhaji.singularity.ui.feedback.rememberHapticClick
import com.kanhaji.singularity.ui.feedback.rememberTransitionSettled
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import org.koin.androidx.compose.koinViewModel

@Composable
fun SystemMonitorScreen(
    viewModel: SystemMonitorViewModel = koinViewModel()
) {
    val navigator = LocalNavigator.current
    val listState = rememberLazyListState()
    val collapsingState = rememberCollapsingTopBarState()
    val collapsingConnection = rememberCollapsingTopBarConnection(
        state = collapsingState,
        canExpand = { listState.firstVisibleItemIndex == 0 && listState.firstVisibleItemScrollOffset == 0 }
    )

    val state by viewModel.uiState.collectAsState()
    val searchQuery by viewModel.searchQuery.collectAsState()
    var pendingSignal by remember { mutableStateOf<Pair<ProcessSample, ProcessSignal>?>(null) }
    val onRequestSignal = remember { { p: ProcessSample, sig: ProcessSignal -> pendingSignal = p to sig } }
    val pauseAction = rememberHapticClick(onClick = viewModel::togglePause)
    val isTransitionSettled = rememberTransitionSettled()

    LaunchedEffect(listState, viewModel) {
        snapshotFlow { listState.isScrollInProgress }
            .distinctUntilChanged()
            .collectLatest { scrolling ->
                viewModel.setScrollInProgress(scrolling)
            }
    }

    LaunchedEffect(viewModel) {
        viewModel.snackbarMessages.collect { message ->
            AppSnackbar.show(message)
        }
    }

    ScreenScaffold(
        modifier = Modifier.nestedScroll(collapsingConnection),
        containerColor = Color.Transparent,
        topBar = {
            SmoothCollapsingTopBar(
                title = "System Monitor",
                showBack = true,
                onBack = { navigator.pop() },
                actions = {
                    IconButton(onClick = pauseAction) {
                        Icon(
                            if (state.options.isPaused) Icons.Outlined.PlayArrow else Icons.Outlined.Pause,
                            "Pause or Resume 1s stream"
                        )
                    }
                },
                state = collapsingState
            )
        }
    ) { innerPadding ->
        val activeSnapshot = state.snapshot
        if (activeSnapshot == null || !isTransitionSettled) {
            MonitorConnectingPlaceholder(
                streamError = state.streamError,
                modifier = Modifier.fillMaxSize().padding(innerPadding).padding(16.dp)
            )
            return@ScreenScaffold
        }

        LazyColumn(
            state = listState,
            modifier = Modifier.fillMaxSize().padding(horizontal = 16.dp),
            contentPadding = PaddingValues(top = innerPadding.calculateTopPadding() + 8.dp, bottom = innerPadding.calculateBottomPadding() + 28.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            item(key = "summary_card", contentType = "summary") {
                MonitorSummaryCard(
                    snapshot = activeSnapshot,
                    cpuHistory = state.cpuHistory,
                    ramHistory = state.ramHistory,
                    options = state.options,
                    onTogglePerCore = viewModel::togglePerCoreScale,
                    onToggleKernelThreads = viewModel::toggleKernelThreads
                )
            }
            item(key = "controls_bar", contentType = "controls") {
                MonitorControlsBar(
                    searchQuery = searchQuery,
                    options = state.options,
                    onSearchChange = viewModel::setSearchQuery,
                    onSelectSort = viewModel::selectSort,
                    onToggleGroupApps = viewModel::toggleGroupApps,
                    onTogglePause = viewModel::togglePause
                )
            }
            item(key = "proc_header", contentType = "header") {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 4.dp, start = 4.dp, end = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(
                        text = "Running Processes (${state.processes.size})",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold,
                        fontSize = 16.sp,
                        color = MaterialTheme.colorScheme.primary
                    )
                    if (state.isOrderLocked && !state.options.isPaused) {
                        FeatureStatusPill(status = "Order locked", isHighlighted = true)
                    }
                }
            }
            items(
                items = state.processes,
                key = { it.pid },
                contentType = { "process" }
            ) { proc ->
                val isExp = state.expandedPid == proc.pid
                ExpandableProcessCard(
                    process = proc,
                    coreCount = activeSnapshot.coreCount,
                    perCoreScale = state.options.perCoreScale,
                    isExpanded = isExp,
                    detail = if (isExp) state.expandedDetail else null,
                    cpuHistory = if (isExp) state.expandedCpuHistory else FloatSeries.Empty,
                    onToggleExpand = viewModel::toggleExpandPid,
                    onRequestSignal = onRequestSignal
                )
            }
        }
    }

    pendingSignal?.let { (proc, sig) ->
        val isKill = sig == ProcessSignal.KILL || sig == ProcessSignal.TERM
        SingularityConfirmDialog(
            title = sig.label,
            message = "Send ${sig.label} to '${proc.name}' (PID ${proc.pid})?",
            confirmText = if (sig == ProcessSignal.KILL) "Force Kill" else "Send Signal",
            isDestructive = isKill,
            icon = Icons.Outlined.WarningAmber,
            onDismissRequest = { pendingSignal = null },
            onConfirm = {
                pendingSignal = null
                viewModel.sendProcessSignal(proc, sig)
            }
        )
    }
}

@Composable
private fun MonitorConnectingPlaceholder(streamError: String?, modifier: Modifier = Modifier) {
    Box(modifier = modifier, contentAlignment = Alignment.Center) {
        SurfaceCard(
            cornerRadius = 20.dp,
            elevation = 0.dp,
            color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.35f),
            borderWidth = 1.dp,
            borderColor = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.4f),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(
                modifier = Modifier.padding(20.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                if (streamError == null) {
                    CircularProgressIndicator(modifier = Modifier.size(28.dp), strokeWidth = 2.5.dp)
                    Text("Connecting to PC monitor stream...", fontSize = 14.sp, fontWeight = FontWeight.Medium)
                } else {
                    Icon(Icons.Outlined.WarningAmber, null, tint = MaterialTheme.colorScheme.error, modifier = Modifier.size(28.dp))
                    Text(streamError, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                    Text("Ensure Singularity daemon is active on your laptop.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}
