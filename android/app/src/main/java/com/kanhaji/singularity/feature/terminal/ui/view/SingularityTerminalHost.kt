package com.kanhaji.singularity.feature.terminal.ui.view

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Color
import android.util.Log
import android.util.TypedValue
import android.view.HapticFeedbackConstants
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.inputmethod.InputMethodManager
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import com.kanhaji.singularity.feature.terminal.data.TerminalPreferencesStore
import com.kanhaji.singularity.feature.terminal.model.NeovideCursorConfig
import com.kanhaji.singularity.feature.terminal.model.TerminalScreenCallbacks
import com.kanhaji.singularity.feature.terminal.model.TerminalSessionHandle
import com.kanhaji.singularity.feature.terminal.ui.cursor.NeovideCursorOverlay
import com.termux.terminal.TerminalSession
import com.termux.view.TerminalView
import com.termux.view.TerminalViewClient

@Composable
fun SingularityTerminalHost(
    sessionHandle: TerminalSessionHandle?,
    resolvedPalette: ResolvedTerminalPalette,
    cursorConfig: NeovideCursorConfig,
    fontSizeSp: Float,
    ctrlState: ModifierKeyState,
    altState: ModifierKeyState,
    onConsumeLatchedModifiers: () -> Unit,
    onFontSizeChange: (Float) -> Unit,
    onTerminalViewReady: (TerminalView) -> Unit,
    modifier: Modifier = Modifier
) {
    val context = LocalContext.current
    val terminalTypeface = remember(context) { TerminalKeyMapper.loadTerminalTypeface(context) }
    val latestCtrl by rememberUpdatedState(ctrlState)
    val latestAlt by rememberUpdatedState(altState)
    val latestConsume by rememberUpdatedState(onConsumeLatchedModifiers)
    val latestOnFontChange by rememberUpdatedState(onFontSizeChange)
    val latestPalette by rememberUpdatedState(resolvedPalette)

    val viewHolder = remember {
        object {
            var terminalView: TerminalView? = null
            var overlay: NeovideCursorOverlay? = null
            var liveFontSizeSp: Float = fontSizeSp
        }
    }

    val screenCallbacks = remember(context) {
        object : TerminalScreenCallbacks {
            override fun onScreenUpdated() {
                val tv = viewHolder.terminalView ?: return
                tv.onScreenUpdated()
                viewHolder.overlay?.triggerUpdate()
            }

            override fun onCopyToClipboard(text: String) {
                copyTerminalSelection(context, text)
            }

            override fun onPasteFromClipboard() {
                val text = readClipboardText(context) ?: return
                val emu = viewHolder.terminalView?.mEmulator
                if (emu != null) emu.paste(text)
            }

            override fun onBell() {
                viewHolder.terminalView?.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
            }
        }
    }

    val viewClient = remember(context) {
        object : TerminalViewClient {
            override fun onScale(scale: Float): Float {
                if (scale < 0.94f || scale > 1.06f) {
                    val prevPx = spToTerminalPx(context, viewHolder.liveFontSizeSp)
                    var nextSize = (viewHolder.liveFontSizeSp * scale).coerceIn(
                        TerminalPreferencesStore.MIN_FONT_SIZE_SP,
                        TerminalPreferencesStore.MAX_FONT_SIZE_SP
                    )
                    var nextPx = spToTerminalPx(context, nextSize)
                    if (nextPx == prevPx) {
                        val pxPerSp = TypedValue.applyDimension(
                            TypedValue.COMPLEX_UNIT_SP,
                            1f,
                            context.resources.displayMetrics
                        ).coerceAtLeast(1f)
                        nextPx = (if (scale > 1f) prevPx + 1 else prevPx - 1).coerceIn(6, 120)
                        nextSize = (nextPx / pxPerSp).coerceIn(
                            TerminalPreferencesStore.MIN_FONT_SIZE_SP,
                            TerminalPreferencesStore.MAX_FONT_SIZE_SP
                        )
                    }
                    viewHolder.liveFontSizeSp = nextSize
                    val tv = viewHolder.terminalView
                    if (tv != null && (tv.renderer == null || tv.renderer.textSize != nextPx)) {
                        tv.setTextSize(nextPx)
                    }
                    latestOnFontChange(nextSize)
                    return 1.0f
                }
                return scale
            }

            override fun onSingleTapUp(e: MotionEvent) {
                viewHolder.terminalView?.requestFocus()
            }

            override fun onDoubleTap(e: MotionEvent): Boolean {
                val tv = viewHolder.terminalView ?: return false
                tv.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
                toggleTerminalSoftKeyboard(tv)
                return true
            }

            override fun shouldBackButtonBeMappedToEscape(): Boolean = false
            override fun shouldEnforceCharBasedInput(): Boolean = true
            override fun shouldUseCtrlSpaceWorkaround(): Boolean = false
            override fun isTerminalViewSelected(): Boolean = true
            override fun copyModeChanged(copyMode: Boolean) = Unit

            override fun onKeyDown(keyCode: Int, e: KeyEvent, session: TerminalSession): Boolean {
                if (latestCtrl.isActive() || latestAlt.isActive()) latestConsume()
                return false
            }

            override fun onKeyUp(keyCode: Int, e: KeyEvent): Boolean = false

            override fun onLongPress(event: MotionEvent): Boolean {
                val tv = viewHolder.terminalView ?: return false
                tv.startTextSelectionMode(event)
                return true
            }

            override fun readControlKey(): Boolean = latestCtrl.isActive()
            override fun readAltKey(): Boolean = latestAlt.isActive()
            override fun readShiftKey(): Boolean = false
            override fun readFnKey(): Boolean = false

            override fun onCodePoint(codePoint: Int, ctrlDown: Boolean, session: TerminalSession): Boolean {
                if (latestCtrl.isActive() || latestAlt.isActive()) latestConsume()
                return false
            }

            override fun onEmulatorSet() {
                viewHolder.terminalView?.mEmulator?.let { emu ->
                    TerminalThemeResolver.applyToEmulator(emu, latestPalette)
                }
                viewHolder.overlay?.setInverseTextColorArgb(latestPalette.cursorInverseTextArgb)
                viewHolder.overlay?.triggerUpdate()
                viewHolder.terminalView?.invalidate()
            }

            override fun logError(tag: String, message: String) { Log.e(tag, message) }
            override fun logWarn(tag: String, message: String) { Log.w(tag, message) }
            override fun logInfo(tag: String, message: String) { Log.i(tag, message) }
            override fun logDebug(tag: String, message: String) = Unit
            override fun logVerbose(tag: String, message: String) = Unit
            override fun logStackTraceWithMessage(tag: String, message: String, e: Exception) { Log.e(tag, message, e) }
            override fun logStackTrace(tag: String, e: Exception) { Log.e(tag, "error", e) }
        }
    }

    LaunchedEffect(cursorConfig) {
        viewHolder.overlay?.updateConfig(cursorConfig)
    }

    LaunchedEffect(resolvedPalette) {
        val tv = viewHolder.terminalView ?: return@LaunchedEffect
        applyPaletteToHostView(tv, viewHolder.overlay, resolvedPalette)
    }

    LaunchedEffect(fontSizeSp) {
        viewHolder.liveFontSizeSp = fontSizeSp
        val tv = viewHolder.terminalView ?: return@LaunchedEffect
        val px = spToTerminalPx(context, fontSizeSp)
        if (tv.renderer == null || tv.renderer.textSize != px) {
            tv.setTextSize(px)
        }
    }

    DisposableEffect(sessionHandle) {
        val tv = viewHolder.terminalView
        val termuxSession = sessionHandle?.androidTerminalSession()
        sessionHandle?.attachScreenCallbacks(screenCallbacks)
        if (tv != null && termuxSession != null) {
            tv.attachSession(termuxSession)
            applyPaletteToHostView(tv, viewHolder.overlay, latestPalette)
            viewHolder.overlay?.triggerUpdate()
        }
        onDispose {
            sessionHandle?.attachScreenCallbacks(null)
        }
    }

    DisposableEffect(Unit) {
        onDispose {
            viewHolder.overlay?.detach()
            viewHolder.terminalView = null
            viewHolder.overlay = null
        }
    }

    AndroidView(
        modifier = modifier,
        factory = { ctx ->
            val tv = TerminalView(ctx, null).apply {
                isFocusable = true
                isFocusableInTouchMode = true
                isClickable = true
                setTerminalViewClient(viewClient)
                setTextSize(spToTerminalPx(ctx, fontSizeSp))
                setTypeface(terminalTypeface)
            }
            val overlay = NeovideCursorOverlay(tv, cursorConfig)
            tv.setCursorOverlayDrawer(overlay)
            viewHolder.terminalView = tv
            viewHolder.overlay = overlay
            applyPaletteToHostView(tv, overlay, resolvedPalette)
            sessionHandle?.attachScreenCallbacks(screenCallbacks)
            sessionHandle?.androidTerminalSession()?.let { termuxSession ->
                tv.attachSession(termuxSession)
                applyPaletteToHostView(tv, overlay, resolvedPalette)
            }
            onTerminalViewReady(tv)
            tv
        },
        update = { tv ->
            val termuxSession = sessionHandle?.androidTerminalSession()
            if (termuxSession != null && tv.currentSession?.mHandle != termuxSession.mHandle) {
                tv.attachSession(termuxSession)
            }
            applyPaletteToHostView(tv, viewHolder.overlay, resolvedPalette)
            viewHolder.overlay?.updateConfig(cursorConfig)
        }
    )
}

private fun applyPaletteToHostView(
    tv: TerminalView,
    overlay: NeovideCursorOverlay?,
    palette: ResolvedTerminalPalette
) {
    val viewBg = if (palette.isTransparentViewport) Color.TRANSPARENT else palette.backgroundArgb
    tv.setTerminalOpaque(!palette.isTransparentViewport)
    tv.setBackgroundColor(viewBg)
    tv.mEmulator?.let { TerminalThemeResolver.applyToEmulator(it, palette) }
    overlay?.setInverseTextColorArgb(palette.cursorInverseTextArgb)
    tv.invalidate()
}

private fun spToTerminalPx(context: Context, sizeSp: Float): Int =
    TypedValue.applyDimension(
        TypedValue.COMPLEX_UNIT_SP,
        sizeSp,
        context.resources.displayMetrics
    ).toInt().coerceIn(6, 120)

fun hideTerminalSoftKeyboard(view: View) {
    val imm = view.context.getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager ?: return
    imm.hideSoftInputFromWindow(view.windowToken, 0)
}

fun toggleTerminalSoftKeyboard(view: View) {
    val imm = view.context.getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager ?: return
    val imeVisible = ViewCompat.getRootWindowInsets(view)?.isVisible(WindowInsetsCompat.Type.ime()) == true
    if (imeVisible) {
        imm.hideSoftInputFromWindow(view.windowToken, 0)
    } else {
        view.requestFocus()
        imm.showSoftInput(view, 0)
    }
}

fun copyTerminalSelection(context: Context, text: String) {
    val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return
    cm.setPrimaryClip(ClipData.newPlainText("Singularity Terminal", text))
}

fun readClipboardText(context: Context): String? {
    val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return null
    val item = cm.primaryClip?.getItemAt(0) ?: return null
    return item.coerceToText(context)?.toString()
}
