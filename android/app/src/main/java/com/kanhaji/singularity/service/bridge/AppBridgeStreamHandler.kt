package com.kanhaji.singularity.service.bridge

import android.app.KeyguardManager
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Log
import com.kanhaji.singularity.biometric.BiometricAuthActivity
import com.kanhaji.singularity.feature.auth.data.AuthSettingsManager
import com.kanhaji.singularity.feature.media.MediaControlManager
import com.kanhaji.singularity.feature.media.model.MediaState
import com.kanhaji.singularity.feature.media.session.SingularityMediaListenerService
import com.kanhaji.singularity.service.AppBridgeService
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.BufferedReader
import java.io.InputStream
import java.io.InputStreamReader
import java.io.OutputStream
import java.io.PrintWriter

object AppBridgeStreamHandler {
    private const val TAG = "SingularityStreamHandler"

    suspend fun handleStream(
        context: Context,
        inputStream: InputStream,
        outputStream: OutputStream,
        onTerminate: () -> Unit,
        onClose: () -> Unit
    ) = withContext(Dispatchers.IO) {
        AppBridgeState.activeConnections.set(AppBridgeState.connectionTracker.onStreamOpened())
        var isLockSession = false
        try {
            val reader = BufferedReader(InputStreamReader(inputStream))
            val writer = PrintWriter(outputStream, true)
            var line: String?
            while (reader.readLine().also { line = it } != null) {
                val reqStr = line?.trim() ?: continue
                if (reqStr.isEmpty()) continue
                AppBridgeState.lastPacketReceivedMs.set(System.currentTimeMillis())
                val json = try { JSONObject(reqStr) } catch (_: Exception) {
                    writer.println(JSONObject().put("status", "error").put("message", "invalid json").toString())
                    continue
                }
                if (json.optString("action") == "lock_state") {
                    isLockSession = AppBridgeState.connectionTracker.promoteToLockSession(isLockSession)
                    if (!AppBridgeState.isPcConnected.value) {
                        AppBridgeState.isPcConnected.value = true
                        AppBridgeNotificationHelper.updateHighwayNotification(context, true)
                        SingularityMediaListenerService.getInstance()?.seedActiveNotifications()
                    }
                }
                val resp = dispatchAction(context, json, writer, onTerminate)
                if (resp != null) writer.println(resp.toString())
            }
        } catch (e: Exception) {
            Log.d(TAG, "Stream ended: ${e.message}")
        } finally {
            val shouldDisconnect = AppBridgeState.connectionTracker.onStreamClosed(isLockSession)
            AppBridgeState.activeConnections.set(AppBridgeState.connectionTracker.activeTotalCount())
            if (shouldDisconnect) {
                AppBridgeState.isPcConnected.value = false
                AppBridgeService.onPcDisconnected(context)
            }
            onClose()
        }
    }

    private suspend fun dispatchAction(context: Context, json: JSONObject, writer: PrintWriter, onTerminate: () -> Unit): JSONObject? {
        return when (json.optString("action")) {
            "ping" -> JSONObject().put("status", "pong")
            "status" -> JSONObject()
                .put("status", "online")
                .put("package", context.packageName)
                .put("device_name", com.kanhaji.singularity.util.DeviceIdentityHelper.getFriendlyDeviceName(context))
                .put("model", android.os.Build.MODEL)
            "shutdown", "terminate_service" -> {
                writer.println(JSONObject().put("status", "shutting_down").toString())
                writer.flush()
                onTerminate()
                null
            }
            "authenticate" -> {
                val reason = json.optString("reason", "Host Authentication")
                val timeout = json.optLong("timeout_secs", 15L)
                val authAction = json.optString("auth_action", json.optString("action_type", "sudo"))
                val nonce = json.optString("nonce", "").ifBlank { null }
                val timestampSecs = json.optLong("timestamp", System.currentTimeMillis() / 1000L)
                val friendlyName = com.kanhaji.singularity.util.DeviceIdentityHelper.getFriendlyDeviceName(context)
                BiometricAuthBridge.processBiometricAuth(context, authAction, reason, timeout, nonce, timestampSecs) { event, attempt, message ->
                    try {
                        val pJson = JSONObject()
                            .put("event", event)
                            .put("attempt", attempt)
                            .put("device_name", friendlyName)
                        if (message != null) pJson.put("message", message)
                        writer.println(pJson.toString())
                        writer.flush()
                    } catch (_: Exception) {}
                }
            }
            "pair", "get_public_key" -> {
                val pubkey = com.kanhaji.singularity.security.KeystoreManager.getOrGeneratePublicKeyBase64()
                val friendlyName = com.kanhaji.singularity.util.DeviceIdentityHelper.getFriendlyDeviceName(context)
                JSONObject()
                    .put("status", "ok")
                    .put("device_id", android.os.Build.MODEL)
                    .put("device_name", friendlyName)
                    .put("model", android.os.Build.MODEL)
                    .put("public_key", pubkey)
            }
            "cancel_auth" -> {
                BiometricAuthBridge.rejectActiveAuth("Cancelled by user on host")
                BiometricAuthActivity.dismissActivePrompt()
                AppBridgeNotificationHelper.cancelAuthNotification(context)
                JSONObject().put("status", "cancelled")
            }
            "find_device", "ring_device" -> {
                val ring = json.optBoolean("ring", true)
                if (ring) {
                    com.kanhaji.singularity.feature.find.DeviceRinger.start(context, force = true)
                } else {
                    com.kanhaji.singularity.feature.find.DeviceRinger.stop(context)
                }
                JSONObject()
                    .put("status", "ok")
                    .put("ringing", com.kanhaji.singularity.feature.find.DeviceRinger.isRinging.value)
            }
            "lock_state" -> handleLockState(context, json)
            else -> JSONObject().put("status", "unknown_action")
        }
    }

    private fun handleLockState(context: Context, json: JSONObject): JSONObject {
        AppBridgeState.updateLockState(json)
        try { MediaControlManager.getInstance(context).updateMedia(AppBridgeState.currentMediaState.value) } catch (_: Exception) {}
        AppBridgePayloadHelper.parsePhoneMediaAction(json)?.let {
            SingularityMediaListenerService.tracker.executeAction(it)
        }
        AppBridgePayloadHelper.parseAudioSinks(json)?.let { sinks ->
            AppBridgeState.availableLaptopAudioSinks.value = sinks
            com.kanhaji.singularity.feature.audio.route.AudioRoutePreferences.restoreIfAvailable(sinks)
        }
        val (hasPhoneSink, phoneSink) = AppBridgePayloadHelper.parseDaemonPhoneAudioSink(json)
        AppBridgeState.reconcileDaemonPhoneAudioSink(hasPhoneSink, phoneSink)
        AppBridgeState.activeAudioRoute.value = AppBridgePayloadHelper.parseActiveAudioRoute(json)

        if (json.has("ring_phone")) {
            val ring = json.optBoolean("ring_phone")
            if (ring) {
                com.kanhaji.singularity.feature.find.DeviceRinger.start(context)
            } else {
                com.kanhaji.singularity.feature.find.DeviceRinger.stop(context)
            }
        }

        val desktopNotifs = json.optJSONArray("desktop_notifications")
        if (desktopNotifs != null) {
            for (i in 0 until desktopNotifs.length()) {
                desktopNotifs.optJSONObject(i)?.let {
                    val notif = com.kanhaji.singularity.feature.notification.model.DesktopNotification.fromJson(it)
                    com.kanhaji.singularity.feature.notification.DesktopNotificationDisplayer.show(context, notif)
                }
            }
        }

        val actionInvokes = json.optJSONArray("notification_action_invokes")
        if (actionInvokes != null) {
            for (i in 0 until actionInvokes.length()) {
                actionInvokes.optJSONObject(i)?.let {
                    val invoke = com.kanhaji.singularity.feature.notification.model.NotificationActionInvoke.fromJson(it)
                    com.kanhaji.singularity.feature.notification.NotificationActionCache.invoke(
                        context,
                        invoke.id,
                        invoke.actionId,
                        invoke.replyText
                    )
                }
            }
        }

        val desktopDismissals = json.optJSONArray("desktop_dismissals")
        if (desktopDismissals != null) {
            for (i in 0 until desktopDismissals.length()) {
                desktopDismissals.optJSONObject(i)?.let {
                    val id = it.optString("id")
                    if (id.isNotEmpty()) {
                        val numId = id.toIntOrNull()
                        if (numId != null) {
                            com.kanhaji.singularity.feature.notification.DesktopNotificationDisplayer.cancel(context, numId)
                        } else {
                            com.kanhaji.singularity.feature.notification.PhoneNotificationTracker.cancelPhoneNotification(id)
                        }
                    }
                }
            }
        }

        val locked = json.optBoolean("locked", false)
        val loggedIn = json.optBoolean("logged_in", json.optBoolean("isLoggedIn", false))
        AppBridgePayloadHelper.parseRefreshClipboard(json)?.let { refreshText ->
            Handler(Looper.getMainLooper()).post {
                try {
                    val km = context.getSystemService(KeyguardManager::class.java)
                    if (km?.isKeyguardLocked != true) {
                        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                        cm?.setPrimaryClip(ClipData.newPlainText(null, refreshText))
                    }
                } catch (e: Exception) {
                    Log.w(TAG, "Clipboard refresh failed: ${e.message}")
                }
            }
        }
        LockTransitionHelper.handleLockTransition(context, locked, loggedIn)
        val friendlyName = com.kanhaji.singularity.util.DeviceIdentityHelper.getFriendlyDeviceName(context)
        return AppBridgePayloadHelper.buildLockResponse(locked, loggedIn, deviceName = friendlyName)
    }
}
