package com.kanhaji.singularity.feature.terminal.ui.view

import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import com.google.common.truth.Truth.assertThat
import com.kanhaji.singularity.feature.terminal.model.TerminalPalettePreset
import org.junit.Test

class TerminalThemeResolverTest {

    @Test
    fun resolve_appTheme_dark_followsSchemeAndEnablesPassThroughViewport() {
        val scheme = darkColorScheme(
            primary = Color(0xFF8AB4F8),
            onPrimary = Color(0xFF002F65),
            secondary = Color(0xFFA8C7FA),
            tertiary = Color(0xFFD7AEFB),
            background = Color(0xFF000000),
            onBackground = Color(0xFFE6EDF7)
        )

        val palette = TerminalThemeResolver.resolve(TerminalPalettePreset.APP_THEME, scheme)

        assertThat(palette.isDark).isTrue()
        assertThat(palette.isTransparentViewport).isTrue()
        assertThat(palette.backgroundArgb).isEqualTo(Color(0xFF000000).toArgb())
        assertThat(palette.foregroundArgb).isEqualTo(Color(0xFFE6EDF7).toArgb())
        assertThat(palette.cursorArgb).isEqualTo(Color(0xFF8AB4F8).toArgb())
        assertThat(palette.cursorInverseTextArgb).isEqualTo(Color(0xFF002F65).toArgb())
        assertThat(palette.topBarArgb).isEqualTo(Color.Transparent.toArgb())
        assertThat(palette.dockArgb).isEqualTo(Color.Transparent.toArgb())
        assertThat(palette.ansi16[4]).isEqualTo(Color(0xFF8AB4F8).toArgb())
        assertThat(palette.ansi16[5]).isEqualTo(Color(0xFFD7AEFB).toArgb())
    }

    @Test
    fun resolve_appTheme_light_detectsLightModeAndHighContrastText() {
        val scheme = lightColorScheme(
            primary = Color(0xFF1A73E8),
            onPrimary = Color(0xFFFFFFFF),
            background = Color(0xFFF8F9FC),
            onBackground = Color(0xFF1A1C1E)
        )

        val palette = TerminalThemeResolver.resolve(TerminalPalettePreset.APP_THEME, scheme)

        assertThat(palette.isDark).isFalse()
        assertThat(palette.isTransparentViewport).isTrue()
        assertThat(palette.backgroundArgb).isEqualTo(Color(0xFFF8F9FC).toArgb())
        assertThat(palette.foregroundArgb).isEqualTo(Color(0xFF1A1C1E).toArgb())
        assertThat(palette.cursorArgb).isEqualTo(Color(0xFF1A73E8).toArgb())
        assertThat(palette.cursorInverseTextArgb).isEqualTo(Color(0xFFFFFFFF).toArgb())
    }

    @Test
    fun resolve_staticPresets_keepOpaqueCanvasAndExactColors() {
        val scheme = darkColorScheme()
        val oled = TerminalThemeResolver.resolve(TerminalPalettePreset.OLED_MIDNIGHT, scheme)

        assertThat(oled.isTransparentViewport).isFalse()
        assertThat(oled.backgroundArgb).isEqualTo(TerminalPalettePreset.OLED_MIDNIGHT.backgroundArgb)
        assertThat(oled.cursorInverseTextArgb).isEqualTo(TerminalPalettePreset.OLED_MIDNIGHT.backgroundArgb)
    }
}
