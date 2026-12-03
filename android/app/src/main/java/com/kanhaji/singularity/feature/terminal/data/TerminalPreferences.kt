package com.kanhaji.singularity.feature.terminal.data

import com.kanhaji.core.storage.provider.KSafeProvider
import com.kanhaji.singularity.feature.terminal.model.NeovideCursorConfig
import com.kanhaji.singularity.feature.terminal.model.TerminalCursorShape
import com.kanhaji.singularity.feature.terminal.model.TerminalPalettePreset
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import org.json.JSONObject

interface TerminalPreferencesStore {
    fun loadFontSizeSp(): Float
    fun saveFontSizeSp(sizeSp: Float)
    fun loadPalettePreset(): TerminalPalettePreset
    fun savePalettePreset(preset: TerminalPalettePreset)
    fun loadCursorConfig(): NeovideCursorConfig
    fun saveCursorConfig(config: NeovideCursorConfig)

    companion object {
        const val DEFAULT_FONT_SIZE_SP = 8.0f
        const val MIN_FONT_SIZE_SP = 3.0f
        const val MAX_FONT_SIZE_SP = 32.0f
    }
}

class InMemoryTerminalPreferences(
    private var fontSizeSp: Float = TerminalPreferencesStore.DEFAULT_FONT_SIZE_SP,
    private var palettePreset: TerminalPalettePreset = TerminalPalettePreset.APP_THEME,
    private var cursorConfig: NeovideCursorConfig = NeovideCursorConfig()
) : TerminalPreferencesStore {
    override fun loadFontSizeSp(): Float = fontSizeSp
    override fun saveFontSizeSp(sizeSp: Float) {
        fontSizeSp = sizeSp.coerceIn(TerminalPreferencesStore.MIN_FONT_SIZE_SP, TerminalPreferencesStore.MAX_FONT_SIZE_SP)
    }

    override fun loadPalettePreset(): TerminalPalettePreset = palettePreset
    override fun savePalettePreset(preset: TerminalPalettePreset) {
        palettePreset = preset
    }

    override fun loadCursorConfig(): NeovideCursorConfig = cursorConfig
    override fun saveCursorConfig(config: NeovideCursorConfig) {
        cursorConfig = config
    }
}

object KSafeTerminalPreferences : TerminalPreferencesStore {
    private const val KEY_FONT_SIZE_SP = "terminal_font_size_sp"
    private const val KEY_PALETTE_PRESET = "terminal_palette_preset"
    private const val KEY_CURSOR_CONFIG = "terminal_cursor_config_json"

    private val ioScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    @Volatile
    private var cachedFontSizeSp: Float? = null

    @Volatile
    private var cachedPalettePreset: TerminalPalettePreset? = null

    @Volatile
    private var cachedCursorConfig: NeovideCursorConfig? = null

    /** Pre-warms cached preferences off the Main thread so navigation never blocks on KSafe/DataStore. */
    fun preload() {
        loadFontSizeSp()
        loadPalettePreset()
        loadCursorConfig()
    }

    override fun loadFontSizeSp(): Float {
        cachedFontSizeSp?.let { return it }
        val loaded = runCatching {
            KSafeProvider.prefs.getDirect(KEY_FONT_SIZE_SP, TerminalPreferencesStore.DEFAULT_FONT_SIZE_SP)
        }.getOrDefault(TerminalPreferencesStore.DEFAULT_FONT_SIZE_SP)
            .coerceIn(TerminalPreferencesStore.MIN_FONT_SIZE_SP, TerminalPreferencesStore.MAX_FONT_SIZE_SP)
        cachedFontSizeSp = loaded
        return loaded
    }

    override fun saveFontSizeSp(sizeSp: Float) {
        val clamped = sizeSp.coerceIn(TerminalPreferencesStore.MIN_FONT_SIZE_SP, TerminalPreferencesStore.MAX_FONT_SIZE_SP)
        cachedFontSizeSp = clamped
        ioScope.launch {
            runCatching { KSafeProvider.prefs.putDirect(KEY_FONT_SIZE_SP, clamped) }
        }
    }

    override fun loadPalettePreset(): TerminalPalettePreset {
        cachedPalettePreset?.let { return it }
        val savedName = runCatching {
            KSafeProvider.prefs.getDirect(KEY_PALETTE_PRESET, TerminalPalettePreset.APP_THEME.name)
        }.getOrDefault(TerminalPalettePreset.APP_THEME.name)
        val loaded = TerminalPalettePreset.entries.firstOrNull { it.name == savedName }
            ?: TerminalPalettePreset.APP_THEME
        cachedPalettePreset = loaded
        return loaded
    }

    override fun savePalettePreset(preset: TerminalPalettePreset) {
        cachedPalettePreset = preset
        ioScope.launch {
            runCatching { KSafeProvider.prefs.putDirect(KEY_PALETTE_PRESET, preset.name) }
        }
    }

    override fun loadCursorConfig(): NeovideCursorConfig {
        cachedCursorConfig?.let { return it }
        val loaded = runCatching {
            val raw = KSafeProvider.prefs.getDirect(KEY_CURSOR_CONFIG, "")
            if (raw.isBlank()) return@runCatching NeovideCursorConfig()
            val obj = JSONObject(raw)
            val shapeName = obj.optString("shape", TerminalCursorShape.BLOCK.name)
            NeovideCursorConfig(
                enabled = obj.optBoolean("enabled", true),
                animationLengthSecs = obj.optDouble("animationLengthSecs", 0.14).toFloat(),
                shortAnimationLengthSecs = obj.optDouble("shortAnimationLengthSecs", 0.04).toFloat(),
                trailSize = obj.optDouble("trailSize", 0.72).toFloat(),
                shape = TerminalCursorShape.entries.firstOrNull { it.name == shapeName } ?: TerminalCursorShape.BLOCK,
                followTuiShape = obj.optBoolean("followTuiShape", true),
                smoothScroll = obj.optBoolean("smoothScroll", true),
                glowEnabled = obj.optBoolean("glowEnabled", false)
            )
        }.getOrDefault(NeovideCursorConfig())
        cachedCursorConfig = loaded
        return loaded
    }

    override fun saveCursorConfig(config: NeovideCursorConfig) {
        cachedCursorConfig = config
        ioScope.launch {
            runCatching {
                val raw = JSONObject().apply {
                    put("enabled", config.enabled)
                    put("animationLengthSecs", config.animationLengthSecs.toDouble())
                    put("shortAnimationLengthSecs", config.shortAnimationLengthSecs.toDouble())
                    put("trailSize", config.trailSize.toDouble())
                    put("shape", config.shape.name)
                    put("followTuiShape", config.followTuiShape)
                    put("smoothScroll", config.smoothScroll)
                    put("glowEnabled", config.glowEnabled)
                }.toString()
                KSafeProvider.prefs.putDirect(KEY_CURSOR_CONFIG, raw)
            }
        }
    }
}
