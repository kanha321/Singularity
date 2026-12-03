package com.kanhaji.singularity.feature.terminal.ui.view

import androidx.compose.material3.ColorScheme
import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.toArgb
import com.kanhaji.singularity.feature.terminal.model.TerminalPalettePreset
import com.termux.terminal.TerminalEmulator
import com.termux.terminal.TextStyle

@Immutable
class ResolvedTerminalPalette(
    val preset: TerminalPalettePreset,
    val isDark: Boolean,
    val isTransparentViewport: Boolean,
    val backgroundArgb: Int,
    val viewportScrimArgb: Int,
    val foregroundArgb: Int,
    val cursorArgb: Int,
    val cursorInverseTextArgb: Int,
    val topBarArgb: Int,
    val dockArgb: Int,
    val keyBgArgb: Int,
    val ansi16: IntArray
) {
    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is ResolvedTerminalPalette) return false
        return preset == other.preset &&
            isDark == other.isDark &&
            isTransparentViewport == other.isTransparentViewport &&
            backgroundArgb == other.backgroundArgb &&
            viewportScrimArgb == other.viewportScrimArgb &&
            foregroundArgb == other.foregroundArgb &&
            cursorArgb == other.cursorArgb &&
            cursorInverseTextArgb == other.cursorInverseTextArgb &&
            topBarArgb == other.topBarArgb &&
            dockArgb == other.dockArgb &&
            keyBgArgb == other.keyBgArgb &&
            ansi16.contentEquals(other.ansi16)
    }

    override fun hashCode(): Int {
        var res = preset.hashCode()
        res = 31 * res + isDark.hashCode()
        res = 31 * res + isTransparentViewport.hashCode()
        res = 31 * res + backgroundArgb
        res = 31 * res + viewportScrimArgb
        res = 31 * res + foregroundArgb
        res = 31 * res + cursorArgb
        res = 31 * res + cursorInverseTextArgb
        res = 31 * res + ansi16.contentHashCode()
        return res
    }
}

object TerminalThemeResolver {

    fun resolve(preset: TerminalPalettePreset, scheme: ColorScheme): ResolvedTerminalPalette {
        if (preset == TerminalPalettePreset.APP_THEME) {
            return resolveAppTheme(scheme)
        }
        val bgColor = Color(preset.backgroundArgb)
        val ansi = if (preset == TerminalPalettePreset.CATPPUCCIN_MOCHA) MOCHA_16 else MODERN_16
        return ResolvedTerminalPalette(
            preset = preset,
            isDark = true,
            isTransparentViewport = false,
            backgroundArgb = preset.backgroundArgb,
            viewportScrimArgb = preset.backgroundArgb,
            foregroundArgb = preset.foregroundArgb,
            cursorArgb = preset.cursorArgb,
            cursorInverseTextArgb = preset.backgroundArgb,
            topBarArgb = Color.Transparent.toArgb(),
            dockArgb = Color.Transparent.toArgb(),
            keyBgArgb = scheme.surfaceVariant.copy(alpha = 0.25f).toArgb(),
            ansi16 = ansi
        )
    }

    fun applyToEmulator(emulator: TerminalEmulator, palette: ResolvedTerminalPalette) {
        val colors = emulator.mColors.mCurrentColors
        colors[TextStyle.COLOR_INDEX_BACKGROUND] = palette.backgroundArgb
        colors[TextStyle.COLOR_INDEX_FOREGROUND] = palette.foregroundArgb
        colors[TextStyle.COLOR_INDEX_CURSOR] = palette.cursorArgb
        System.arraycopy(palette.ansi16, 0, colors, 0, palette.ansi16.size.coerceAtMost(16))
    }

    private fun resolveAppTheme(scheme: ColorScheme): ResolvedTerminalPalette {
        val bg = scheme.background
        val isDark = relativeLuminance(bg) < 0.5f
        val baseGreen = if (isDark) Color(0xFF7BE0AD) else Color(0xFF1E7E4E)
        val baseYellow = if (isDark) Color(0xFFF6D27A) else Color(0xFF8C6200)

        val ansi = intArrayOf(
            // 0..7 normal
            scheme.surfaceContainerHigh.toArgb(),
            harmonize(scheme.error, if (isDark) 0.1f else -0.15f, scheme),
            baseGreen.toArgb(),
            baseYellow.toArgb(),
            scheme.primary.toArgb(),
            scheme.tertiary.toArgb(),
            scheme.secondary.toArgb(),
            scheme.onSurfaceVariant.toArgb(),
            // 8..15 bright
            scheme.outline.toArgb(),
            shiftContrast(scheme.error, isDark),
            shiftContrast(baseGreen, isDark),
            shiftContrast(baseYellow, isDark),
            shiftContrast(scheme.primary, isDark),
            shiftContrast(scheme.tertiary, isDark),
            shiftContrast(scheme.secondary, isDark),
            scheme.onBackground.toArgb()
        )

        val windowScrim = if (isDark) {
            scheme.surfaceVariant.copy(alpha = 0.16f)
        } else {
            scheme.surface.copy(alpha = 0.28f)
        }

        return ResolvedTerminalPalette(
            preset = TerminalPalettePreset.APP_THEME,
            isDark = isDark,
            isTransparentViewport = true,
            backgroundArgb = bg.toArgb(),
            viewportScrimArgb = windowScrim.toArgb(),
            foregroundArgb = scheme.onBackground.toArgb(),
            cursorArgb = scheme.primary.toArgb(),
            cursorInverseTextArgb = scheme.onPrimary.toArgb(),
            topBarArgb = Color.Transparent.toArgb(),
            dockArgb = Color.Transparent.toArgb(),
            keyBgArgb = scheme.surfaceVariant.copy(alpha = 0.25f).toArgb(),
            ansi16 = ansi
        )
    }

    private fun relativeLuminance(c: Color): Float =
        0.2126f * c.red + 0.7152f * c.green + 0.0722f * c.blue

    private fun shiftContrast(color: Color, isDark: Boolean): Int {
        val target = if (isDark) Color.White else Color.Black
        return lerp(color, target, 0.18f).toArgb()
    }

    private fun harmonize(color: Color, shift: Float, scheme: ColorScheme): Int =
        if (shift >= 0f) lerp(color, scheme.onBackground, shift).toArgb()
        else lerp(color, Color.Black, -shift).toArgb()

    private val MOCHA_16 = intArrayOf(
        0xFF45475A.toInt(), 0xFFF38BA8.toInt(), 0xFFA6E3A1.toInt(), 0xFFF9E2AF.toInt(),
        0xFF89B4FA.toInt(), 0xFFF5C2E7.toInt(), 0xFF94E2D5.toInt(), 0xFFBAC2DE.toInt(),
        0xFF585B70.toInt(), 0xFFF38BA8.toInt(), 0xFFA6E3A1.toInt(), 0xFFF9E2AF.toInt(),
        0xFF89B4FA.toInt(), 0xFFF5C2E7.toInt(), 0xFF94E2D5.toInt(), 0xFFA6ADC8.toInt()
    )

    private val MODERN_16 = intArrayOf(
        0xFF1C2333.toInt(), 0xFFFF6E7F.toInt(), 0xFF5CE0A0.toInt(), 0xFFFAD07A.toInt(),
        0xFF56A8FF.toInt(), 0xFFD291FF.toInt(), 0xFF5CE0E6.toInt(), 0xFFDCE3F0.toInt(),
        0xFF4A556E.toInt(), 0xFFFF8F9C.toInt(), 0xFF7BF0B8.toInt(), 0xFFFFDF99.toInt(),
        0xFF79C0FF.toInt(), 0xFFE3B8FF.toInt(), 0xFF86F0F5.toInt(), 0xFFFFFFFF.toInt()
    )
}
