package com.kanhaji.singularity.feature.terminal.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Terminal
import androidx.compose.material.icons.outlined.WarningAmber
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kanhaji.core.designsystem.cards.SurfaceCard
import com.kanhaji.core.navigation.navigator.LocalNavigator
import com.kanhaji.core.shell.ui.ScreenScaffold
import com.kanhaji.singularity.feature.terminal.model.TerminalConnectionState
import com.kanhaji.singularity.feature.terminal.model.TerminalTabUi
import com.kanhaji.singularity.feature.terminal.ui.view.SingularityTerminalHost
import com.kanhaji.singularity.feature.terminal.ui.view.TerminalKeyMapper
import com.kanhaji.singularity.feature.terminal.ui.view.TerminalThemeResolver
import com.kanhaji.singularity.feature.terminal.ui.view.hideTerminalSoftKeyboard
import com.kanhaji.singularity.feature.terminal.ui.view.readClipboardText
import com.kanhaji.singularity.feature.terminal.ui.view.toggleTerminalSoftKeyboard
import com.kanhaji.singularity.feature.terminal.viewmodel.TerminalNavEffect
import com.kanhaji.singularity.feature.terminal.viewmodel.TerminalViewModel
import com.kanhaji.singularity.ui.components.AppSnackbar
import com.kanhaji.singularity.ui.components.SingularityConfirmDialog
import com.kanhaji.singularity.ui.feedback.rememberHapticClick
import com.kanhaji.singularity.ui.feedback.rememberTransitionSettled
import com.termux.view.TerminalView
import kotlinx.coroutines.delay
import org.koin.androidx.compose.koinViewModel
import kotlin.math.roundToInt

private val TerminalWindowShape = RoundedCornerShape(16.dp)

@Composable
fun TerminalScreen(
    viewModel: TerminalViewModel = koinViewModel()
) {
    val navigator = LocalNavigator.current
    val context = LocalContext.current
    val state by viewModel.uiState.collectAsState()
    val activeHandle by viewModel.activeHandle.collectAsState()

    var showSettings by remember { mutableStateOf(false) }
    var pendingCloseTab by remember { mutableStateOf<TerminalTabUi?>(null) }
    var terminalViewRef by remember { mutableStateOf<TerminalView?>(null) }
    var showZoomHud by remember { mutableStateOf(false) }
    var lastZoomStamp by remember { mutableFloatStateOf(state.fontSizeSp) }

    LaunchedEffect(viewModel) {
        viewModel.snackbarMessages.collect { msg ->
            AppSnackbar.show(msg)
        }
    }

    LaunchedEffect(viewModel) {
        viewModel.navEffects.collect { effect ->
            when (effect) {
                TerminalNavEffect.CloseScreen -> {
                    terminalViewRef?.let(::hideTerminalSoftKeyboard)
                    navigator.pop()
                }
            }
        }
    }

    LaunchedEffect(state.fontSizeSp) {
        if (state.fontSizeSp != lastZoomStamp) {
            lastZoomStamp = state.fontSizeSp
            showZoomHud = true
            delay(1100L)
            showZoomHud = false
        }
    }

    val colorScheme = MaterialTheme.colorScheme
    val resolvedPalette = remember(state.palettePreset, colorScheme) {
        TerminalThemeResolver.resolve(state.palettePreset, colorScheme)
    }
    val viewportBg = Color(resolvedPalette.viewportScrimArgb)
    val isImeVisible = WindowInsets.ime.getBottom(androidx.compose.ui.platform.LocalDensity.current) > 0
    val isTransitionSettled = rememberTransitionSettled()

    ScreenScaffold(
        containerColor = Color.Transparent,
        contentWindowInsets = WindowInsets(0, 0, 0, 0),
        topBar = {
            TerminalTopBar(
                connectionState = state.connectionState,
                resolvedPalette = resolvedPalette,
                tabs = state.tabs,
                activeTabId = state.activeTabId,
                showQuickCommands = state.showQuickCommands,
                isKeyboardVisible = isImeVisible,
                onBack = {
                    terminalViewRef?.let(::hideTerminalSoftKeyboard)
                    navigator.pop()
                },
                onSelectTab = viewModel::selectTab,
                onCreateTab = viewModel::createNewTab,
                onRequestCloseTab = { tab ->
                    if (tab.isRunning) pendingCloseTab = tab else viewModel.closeTab(tab.id)
                },
                onToggleKeyboard = {
                    terminalViewRef?.let(::toggleTerminalSoftKeyboard)
                },
                onToggleQuickCommands = viewModel::toggleQuickCommands,
                onOpenSettings = { showSettings = true }
            )
        }
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(top = innerPadding.calculateTopPadding())
        ) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .padding(horizontal = 6.dp)
            ) {
                val conn = state.connectionState
                when {
                    conn is TerminalConnectionState.Error -> {
                        TerminalPlaceholderCard(
                            isError = true,
                            message = conn.message,
                            onRetry = viewModel::connectAndSyncSessions,
                            modifier = Modifier.fillMaxSize().padding(14.dp)
                        )
                    }

                    !isTransitionSettled || (conn == TerminalConnectionState.Connecting && activeHandle == null) -> {
                        TerminalWindowContainer(
                            backgroundColor = viewportBg,
                            borderColor = colorScheme.outlineVariant.copy(alpha = 0.45f)
                        ) {
                            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                                if (activeHandle == null) {
                                    CircularProgressIndicator(modifier = Modifier.size(24.dp), strokeWidth = 2.2.dp)
                                }
                            }
                        }
                    }

                    else -> {
                        TerminalWindowContainer(
                            backgroundColor = viewportBg,
                            borderColor = colorScheme.outlineVariant.copy(alpha = 0.45f)
                        ) {
                            SingularityTerminalHost(
                                sessionHandle = activeHandle,
                                resolvedPalette = resolvedPalette,
                                cursorConfig = state.cursorConfig,
                                fontSizeSp = state.fontSizeSp,
                                ctrlState = state.ctrlState,
                                altState = state.altState,
                                onConsumeLatchedModifiers = viewModel::consumeLatchedModifiers,
                                onFontSizeChange = viewModel::updateFontSize,
                                onTerminalViewReady = { terminalViewRef = it },
                                modifier = Modifier.fillMaxSize().padding(horizontal = 6.dp, vertical = 4.dp)
                            )
                        }
                    }
                }

                androidx.compose.animation.AnimatedVisibility(
                    visible = showZoomHud,
                    enter = fadeIn(),
                    exit = fadeOut(),
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(12.dp)
                ) {
                    Surface(
                        shape = RoundedCornerShape(10.dp),
                        color = MaterialTheme.colorScheme.surface.copy(alpha = 0.88f),
                        border = BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.6f))
                    ) {
                        Text(
                            text = TerminalKeyMapper.formatFontSizeSp(state.fontSizeSp),
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp)
                        )
                    }
                }
            }

            TerminalExtraKeysBar(
                resolvedPalette = resolvedPalette,
                ctrlState = state.ctrlState,
                altState = state.altState,
                showQuickCommands = state.showQuickCommands,
                onExtraKey = viewModel::onExtraKeyPressed,
                onQuickCommand = viewModel::sendQuickCommand,
                onInterrupt = viewModel::sendInterruptSignal,
                onPaste = { readClipboardText(context)?.let(viewModel::pasteText) }
            )
        }
    }

    if (showSettings) {
        TerminalSettingsSheet(
            palettePreset = state.palettePreset,
            fontSizeSp = state.fontSizeSp,
            cursorConfig = state.cursorConfig,
            onSelectPalette = viewModel::selectPalette,
            onFontSizeChange = viewModel::updateFontSize,
            onCursorConfigChange = viewModel::updateCursorConfig,
            onSelectShape = viewModel::setCursorShape,
            onDismiss = { showSettings = false }
        )
    }

    pendingCloseTab?.let { tab ->
        SingularityConfirmDialog(
            title = "Close Shell Tab?",
            message = "Terminate running PC shell '${tab.title}'?",
            confirmText = "Close Tab",
            isDestructive = true,
            icon = Icons.Outlined.WarningAmber,
            onDismissRequest = { pendingCloseTab = null },
            onConfirm = {
                pendingCloseTab = null
                viewModel.closeTab(tab.id)
            }
        )
    }
}

@Composable
private fun TerminalWindowContainer(
    backgroundColor: Color,
    borderColor: Color,
    content: @Composable () -> Unit
) {
    Surface(
        modifier = Modifier
            .fillMaxSize()
            .clip(TerminalWindowShape),
        shape = TerminalWindowShape,
        color = backgroundColor,
        border = BorderStroke(1.dp, borderColor),
        content = content
    )
}

@Composable
private fun TerminalPlaceholderCard(
    isError: Boolean,
    message: String,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier
) {
    val retryClick = rememberHapticClick(onClick = onRetry)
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
                modifier = Modifier.padding(22.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                if (!isError) {
                    CircularProgressIndicator(modifier = Modifier.size(28.dp), strokeWidth = 2.5.dp)
                    Text(message, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                } else {
                    Icon(Icons.Outlined.Terminal, null, tint = MaterialTheme.colorScheme.error, modifier = Modifier.size(30.dp))
                    Text(message, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                    Text(
                        "Ensure Singularity daemon is running on your laptop.",
                        fontSize = 12.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Button(onClick = retryClick) {
                        Text("Retry Connection")
                    }
                }
            }
        }
    }
}
