package com.kanhaji.singularity.feature.terminal.viewmodel

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.kanhaji.singularity.feature.terminal.data.InMemoryTerminalPreferences
import com.kanhaji.singularity.feature.terminal.data.TerminalDataSource
import com.kanhaji.singularity.feature.terminal.data.TerminalPreferencesStore
import com.kanhaji.singularity.feature.terminal.model.NeovideCursorConfig
import com.kanhaji.singularity.feature.terminal.model.TerminalConnectionState
import com.kanhaji.singularity.feature.terminal.model.TerminalCursorShape
import com.kanhaji.singularity.feature.terminal.model.TerminalPalettePreset
import com.kanhaji.singularity.feature.terminal.model.TerminalSessionHandle
import com.kanhaji.singularity.feature.terminal.model.TerminalSessionInfo
import com.kanhaji.singularity.feature.terminal.model.TerminalTabUi
import com.kanhaji.singularity.feature.terminal.model.TerminalUiState
import com.kanhaji.singularity.feature.terminal.ui.view.ModifierKeyState
import com.kanhaji.singularity.feature.terminal.ui.view.TerminalExtraKey
import com.kanhaji.singularity.feature.terminal.ui.view.TerminalKeyMapper
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.concurrent.ConcurrentHashMap

sealed interface TerminalNavEffect {
    data object CloseScreen : TerminalNavEffect
}

class TerminalViewModel(
    private val dataSource: TerminalDataSource,
    private val preferences: TerminalPreferencesStore = InMemoryTerminalPreferences()
) : ViewModel() {

    private val handles = LinkedHashMap<String, TerminalSessionHandle>()
    private val observerJobs = ConcurrentHashMap<String, Job>()

    private val _uiState = MutableStateFlow(
        TerminalUiState(
            cursorConfig = preferences.loadCursorConfig(),
            palettePreset = preferences.loadPalettePreset(),
            fontSizeSp = preferences.loadFontSizeSp()
        )
    )
    val uiState: StateFlow<TerminalUiState> = _uiState.asStateFlow()

    private val _activeHandle = MutableStateFlow<TerminalSessionHandle?>(null)
    val activeHandle: StateFlow<TerminalSessionHandle?> = _activeHandle.asStateFlow()

    private val _snackbarMessages = MutableSharedFlow<String>(extraBufferCapacity = 8)
    val snackbarMessages: SharedFlow<String> = _snackbarMessages.asSharedFlow()

    private val _navEffects = MutableSharedFlow<TerminalNavEffect>(extraBufferCapacity = 4)
    val navEffects: SharedFlow<TerminalNavEffect> = _navEffects.asSharedFlow()

    init {
        connectAndSyncSessions()
    }

    fun connectAndSyncSessions() {
        viewModelScope.launch {
            _uiState.update { it.copy(connectionState = TerminalConnectionState.Connecting) }
            val listed = dataSource.listSessions()
            if (listed.isFailure) {
                val msg = listed.exceptionOrNull()?.message ?: "Unable to reach PC terminal daemon"
                _uiState.update { it.copy(connectionState = TerminalConnectionState.Error(msg)) }
                return@launch
            }
            val remote = listed.getOrNull().orEmpty().filter { !it.exited }
            val sessionsToAttach = if (remote.isNotEmpty()) {
                remote
            } else {
                val created = dataSource.createSession(title = "Shell 1")
                if (created.isFailure) {
                    val msg = created.exceptionOrNull()?.message ?: "Failed to spawn PC shell"
                    _uiState.update { it.copy(connectionState = TerminalConnectionState.Error(msg)) }
                    return@launch
                }
                listOfNotNull(created.getOrNull())
            }

            sessionsToAttach.forEach(::ensureHandleForInfo)
            val firstId = _uiState.value.activeTabId ?: sessionsToAttach.firstOrNull()?.id
            syncTabsState(selectTabId = firstId)
            _uiState.update { it.copy(connectionState = TerminalConnectionState.Connected) }
        }
    }

    fun createNewTab() {
        viewModelScope.launch {
            val nextNum = handles.size + 1
            val created = dataSource.createSession(title = "Shell $nextNum")
            if (created.isSuccess) {
                val info = created.getOrThrow()
                ensureHandleForInfo(info)
                syncTabsState(selectTabId = info.id)
                _uiState.update { it.copy(connectionState = TerminalConnectionState.Connected) }
            } else {
                _snackbarMessages.tryEmit(created.exceptionOrNull()?.message ?: "Failed to create shell tab")
            }
        }
    }

    fun selectTab(sessionId: String) {
        if (!handles.containsKey(sessionId)) return
        syncTabsState(selectTabId = sessionId)
    }

    fun closeTab(sessionId: String) {
        observerJobs.remove(sessionId)?.cancel()
        val removed = handles.remove(sessionId) ?: return
        removed.detach()

        val remainingIds = handles.keys
        val nextActiveId = if (_uiState.value.activeTabId == sessionId) {
            remainingIds.lastOrNull()
        } else {
            _uiState.value.activeTabId
        }
        syncTabsState(selectTabId = nextActiveId)

        val shouldCloseScreen = handles.isEmpty()
        viewModelScope.launch {
            withContext(NonCancellable) {
                dataSource.closeSession(sessionId)
            }
        }
        if (shouldCloseScreen) {
            _navEffects.tryEmit(TerminalNavEffect.CloseScreen)
        }
    }

    fun onExtraKeyPressed(key: TerminalExtraKey) {
        when (key) {
            TerminalExtraKey.CTRL -> _uiState.update { it.copy(ctrlState = it.ctrlState.cycle()) }
            TerminalExtraKey.ALT -> _uiState.update { it.copy(altState = it.altState.cycle()) }
            else -> {
                val handle = _activeHandle.value ?: return
                val bytes = TerminalKeyMapper.escapeSequenceFor(key) ?: return
                handle.writeBytes(bytes)
                consumeLatchedModifiers()
            }
        }
    }

    fun consumeLatchedModifiers() {
        _uiState.update { state ->
            val nextCtrl = if (state.ctrlState == ModifierKeyState.LATCHED) ModifierKeyState.OFF else state.ctrlState
            val nextAlt = if (state.altState == ModifierKeyState.LATCHED) ModifierKeyState.OFF else state.altState
            if (nextCtrl == state.ctrlState && nextAlt == state.altState) state
            else state.copy(ctrlState = nextCtrl, altState = nextAlt)
        }
    }

    fun sendQuickCommand(command: String) {
        _activeHandle.value?.writeText(command)
    }

    fun sendInterruptSignal() {
        _activeHandle.value?.sendSignal(2) // SIGINT
    }

    fun pasteText(text: String) {
        if (text.isBlank()) return
        _activeHandle.value?.pasteText(text)
    }

    fun updateFontSize(sizeSp: Float) {
        val clamped = sizeSp.coerceIn(
            TerminalPreferencesStore.MIN_FONT_SIZE_SP,
            TerminalPreferencesStore.MAX_FONT_SIZE_SP
        )
        preferences.saveFontSizeSp(clamped)
        _uiState.update { it.copy(fontSizeSp = clamped) }
    }

    fun selectPalette(preset: TerminalPalettePreset) {
        preferences.savePalettePreset(preset)
        _uiState.update { it.copy(palettePreset = preset) }
    }

    fun updateCursorConfig(transform: (NeovideCursorConfig) -> NeovideCursorConfig) {
        val next = transform(_uiState.value.cursorConfig)
        preferences.saveCursorConfig(next)
        _uiState.update { it.copy(cursorConfig = next) }
    }

    fun setCursorShape(shape: TerminalCursorShape) {
        updateCursorConfig { it.copy(shape = shape, followTuiShape = false) }
    }

    fun toggleQuickCommands() {
        _uiState.update { it.copy(showQuickCommands = !it.showQuickCommands) }
    }

    private fun ensureHandleForInfo(info: TerminalSessionInfo) {
        if (handles.containsKey(info.id)) return
        val handle = dataSource.openSessionHandle(info)
        handles[info.id] = handle
        observerJobs[info.id] = viewModelScope.launch {
            combine(handle.title, handle.isRunning, handle.exitCode) { title, running, code ->
                Triple(title, running, code)
            }.collect { (_, _, code) ->
                if (code != null) {
                    closeTab(handle.sessionId)
                } else {
                    syncTabsState(selectTabId = _uiState.value.activeTabId)
                }
            }
        }
    }

    private fun syncTabsState(selectTabId: String?) {
        val list = handles.values.map { h ->
            TerminalTabUi(
                id = h.sessionId,
                title = h.title.value,
                isRunning = h.isRunning.value,
                exitCode = h.exitCode.value
            )
        }
        val validActive = selectTabId?.takeIf { handles.containsKey(it) } ?: list.firstOrNull()?.id
        _activeHandle.value = validActive?.let { handles[it] }
        _uiState.update { it.copy(tabs = list, activeTabId = validActive) }
    }

    override fun onCleared() {
        super.onCleared()
        observerJobs.values.forEach { it.cancel() }
        observerJobs.clear()
        handles.values.forEach { it.detach() }
        handles.clear()
    }
}
