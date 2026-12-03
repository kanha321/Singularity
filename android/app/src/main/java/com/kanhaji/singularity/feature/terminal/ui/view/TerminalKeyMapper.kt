package com.kanhaji.singularity.feature.terminal.ui.view

import android.content.Context
import android.graphics.Paint
import android.graphics.Typeface
import android.view.KeyEvent
import androidx.compose.ui.text.font.FontFamily

enum class ModifierKeyState {
    OFF, LATCHED, LOCKED;

    fun cycle(): ModifierKeyState = when (this) {
        OFF -> LATCHED
        LATCHED -> LOCKED
        LOCKED -> OFF
    }

    fun isActive(): Boolean = this != OFF
}

enum class TerminalExtraKey(
    val label: String,
    val isModifier: Boolean = false
) {
    ESC("ESC"),
    TAB("TAB"),
    CTRL("CTRL", isModifier = true),
    ALT("ALT", isModifier = true),
    UP("▲"),
    DOWN("▼"),
    LEFT("◀"),
    RIGHT("▶"),
    HOME("HOME"),
    END("END"),
    PGUP("PGUP"),
    PGDN("PGDN"),
    PIPE("|"),
    TILDE("~"),
    SLASH("/"),
    DASH("-"),
    COLON(":"),
    QUOTE("\"")
}

data class QuickCommandChip(val label: String, val commandWithNewline: String)

object TerminalKeyMapper {

    val coreKeysRow: List<TerminalExtraKey> = listOf(
        TerminalExtraKey.ESC,
        TerminalExtraKey.CTRL,
        TerminalExtraKey.ALT,
        TerminalExtraKey.TAB,
        TerminalExtraKey.LEFT,
        TerminalExtraKey.DOWN,
        TerminalExtraKey.UP,
        TerminalExtraKey.RIGHT
    )

    val secondaryKeysRow: List<TerminalExtraKey> = listOf(
        TerminalExtraKey.HOME,
        TerminalExtraKey.END,
        TerminalExtraKey.PGUP,
        TerminalExtraKey.PGDN,
        TerminalExtraKey.SLASH,
        TerminalExtraKey.DASH,
        TerminalExtraKey.TILDE,
        TerminalExtraKey.PIPE,
        TerminalExtraKey.COLON,
        TerminalExtraKey.QUOTE
    )

    val quickCommands: List<QuickCommandChip> = listOf(
        QuickCommandChip("nvim", "nvim\r"),
        QuickCommandChip("yazi", "yazi\r"),
        QuickCommandChip("btop", "btop\r"),
        QuickCommandChip("fastfetch", "fastfetch\r"),
        QuickCommandChip("clear", "clear\r")
    )

    @Volatile
    private var cachedTypeface: Typeface? = null

    @Volatile
    private var cachedFontFamily: FontFamily? = null

    fun preloadTypeface(context: Context) {
        val tf = loadTerminalTypeface(context)
        // Warm native FreeType/Paint glyph metrics off the UI thread.
        Paint(Paint.ANTI_ALIAS_FLAG).apply { typeface = tf }.measureText("X")
    }

    fun loadTerminalTypeface(context: Context): Typeface {
        cachedTypeface?.let { return it }
        val loaded = runCatching { Typeface.createFromAsset(context.applicationContext.assets, "font.ttf") }
            .getOrElse { Typeface.MONOSPACE }
        cachedTypeface = loaded
        cachedFontFamily = FontFamily(loaded)
        return loaded
    }

    fun loadTerminalFontFamily(context: Context): FontFamily {
        cachedFontFamily?.let { return it }
        val tf = loadTerminalTypeface(context)
        return FontFamily(tf).also { cachedFontFamily = it }
    }

    fun formatFontSizeSp(sizeSp: Float): String =
        if (sizeSp < 10f) String.format(java.util.Locale.US, "%.1f sp", sizeSp)
        else "${kotlin.math.round(sizeSp).toInt()} sp"

    fun escapeSequenceFor(key: TerminalExtraKey): ByteArray? = when (key) {
        TerminalExtraKey.ESC -> byteArrayOf(0x1B)
        TerminalExtraKey.TAB -> byteArrayOf(0x09)
        TerminalExtraKey.UP -> "\u001b[A".toByteArray()
        TerminalExtraKey.DOWN -> "\u001b[B".toByteArray()
        TerminalExtraKey.RIGHT -> "\u001b[C".toByteArray()
        TerminalExtraKey.LEFT -> "\u001b[D".toByteArray()
        TerminalExtraKey.HOME -> "\u001b[H".toByteArray()
        TerminalExtraKey.END -> "\u001b[F".toByteArray()
        TerminalExtraKey.PGUP -> "\u001b[5~".toByteArray()
        TerminalExtraKey.PGDN -> "\u001b[6~".toByteArray()
        TerminalExtraKey.PIPE -> "|".toByteArray()
        TerminalExtraKey.TILDE -> "~".toByteArray()
        TerminalExtraKey.SLASH -> "/".toByteArray()
        TerminalExtraKey.DASH -> "-".toByteArray()
        TerminalExtraKey.COLON -> ":".toByteArray()
        TerminalExtraKey.QUOTE -> "\"".toByteArray()
        TerminalExtraKey.CTRL, TerminalExtraKey.ALT -> null
    }

    fun androidKeyCodeForSpecial(key: TerminalExtraKey): Int? = when (key) {
        TerminalExtraKey.UP -> KeyEvent.KEYCODE_DPAD_UP
        TerminalExtraKey.DOWN -> KeyEvent.KEYCODE_DPAD_DOWN
        TerminalExtraKey.LEFT -> KeyEvent.KEYCODE_DPAD_LEFT
        TerminalExtraKey.RIGHT -> KeyEvent.KEYCODE_DPAD_RIGHT
        TerminalExtraKey.HOME -> KeyEvent.KEYCODE_MOVE_HOME
        TerminalExtraKey.END -> KeyEvent.KEYCODE_MOVE_END
        TerminalExtraKey.PGUP -> KeyEvent.KEYCODE_PAGE_UP
        TerminalExtraKey.PGDN -> KeyEvent.KEYCODE_PAGE_DOWN
        TerminalExtraKey.ESC -> KeyEvent.KEYCODE_ESCAPE
        TerminalExtraKey.TAB -> KeyEvent.KEYCODE_TAB
        else -> null
    }
}
