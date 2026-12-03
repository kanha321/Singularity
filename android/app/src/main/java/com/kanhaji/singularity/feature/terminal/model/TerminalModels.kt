package com.kanhaji.singularity.feature.terminal.model

import androidx.compose.runtime.Immutable
import com.kanhaji.singularity.feature.terminal.ui.view.ModifierKeyState
import com.termux.terminal.TerminalSession
import kotlinx.coroutines.flow.StateFlow
import org.json.JSONObject

enum class TerminalCursorShape(val label: String, val termuxStyle: Int) {
    BLOCK("Block", 0),
    UNDERLINE("Underline", 1),
    BAR("Beam", 2)
}

enum class TerminalPalettePreset(
    val label: String,
    val backgroundArgb: Int,
    val foregroundArgb: Int,
    val cursorArgb: Int
) {
    APP_THEME("App Theme", 0xFF0A0D14.toInt(), 0xFFE6EDF7.toInt(), 0xFFA8C7FA.toInt()),
    CATPPUCCIN_MOCHA("Mocha", 0xFF1E1E2E.toInt(), 0xFFCDD6F4.toInt(), 0xFFF5E0DC.toInt()),
    OLED_MIDNIGHT("OLED Pure", 0xFF000000.toInt(), 0xFFF2F4F8.toInt(), 0xFFFFFFFF.toInt())
}

@Immutable
data class NeovideCursorConfig(
    val enabled: Boolean = true,
    val animationLengthSecs: Float = 0.14f,
    val shortAnimationLengthSecs: Float = 0.04f,
    val trailSize: Float = 0.72f,
    val shape: TerminalCursorShape = TerminalCursorShape.BLOCK,
    val followTuiShape: Boolean = true,
    val smoothScroll: Boolean = true,
    val glowEnabled: Boolean = false
)

@Immutable
data class TerminalSessionInfo(
    val id: String,
    val title: String,
    val shell: String,
    val cols: Int,
    val rows: Int,
    val clients: Int,
    val exited: Boolean,
    val exitCode: Int?
) {
    companion object {
        fun fromJson(json: JSONObject): TerminalSessionInfo = TerminalSessionInfo(
            id = json.optString("id", ""),
            title = json.optString("title", "shell"),
            shell = json.optString("shell", "/bin/sh"),
            cols = json.optInt("cols", 80),
            rows = json.optInt("rows", 24),
            clients = json.optInt("clients", 0),
            exited = json.optBoolean("exited", false),
            exitCode = if (json.has("exit_code") && !json.isNull("exit_code")) json.optInt("exit_code") else null
        )
    }
}

sealed interface TerminalWireFrame {
    data class Data(val bytes: ByteArray) : TerminalWireFrame
    data class Resize(val cols: Int, val rows: Int, val xpix: Int, val ypix: Int) : TerminalWireFrame
    data class Signal(val sig: Int) : TerminalWireFrame
    data class Exit(val code: Int) : TerminalWireFrame
}

interface TerminalScreenCallbacks {
    fun onScreenUpdated()
    fun onCopyToClipboard(text: String)
    fun onPasteFromClipboard()
    fun onBell()
}

interface TerminalSessionHandle {
    val sessionId: String
    val title: StateFlow<String>
    val isRunning: StateFlow<Boolean>
    val exitCode: StateFlow<Int?>
    fun attachScreenCallbacks(callbacks: TerminalScreenCallbacks?)
    fun writeBytes(bytes: ByteArray)
    fun writeText(text: String)
    fun sendSignal(sig: Int)
    fun resize(cols: Int, rows: Int, xpix: Int, ypix: Int)
    fun pasteText(text: String)
    fun androidTerminalSession(): TerminalSession?
    fun detach()
}

@Immutable
data class TerminalTabUi(
    val id: String,
    val title: String,
    val isRunning: Boolean,
    val exitCode: Int? = null
)

sealed interface TerminalConnectionState {
    data object Connecting : TerminalConnectionState
    data object Connected : TerminalConnectionState
    data class Error(val message: String) : TerminalConnectionState
}

@Immutable
data class TerminalUiState(
    val connectionState: TerminalConnectionState = TerminalConnectionState.Connecting,
    val tabs: List<TerminalTabUi> = emptyList(),
    val activeTabId: String? = null,
    val cursorConfig: NeovideCursorConfig = NeovideCursorConfig(),
    val palettePreset: TerminalPalettePreset = TerminalPalettePreset.APP_THEME,
    val fontSizeSp: Float = 8.0f,
    val ctrlState: ModifierKeyState = ModifierKeyState.OFF,
    val altState: ModifierKeyState = ModifierKeyState.OFF,
    val showQuickCommands: Boolean = false
)
