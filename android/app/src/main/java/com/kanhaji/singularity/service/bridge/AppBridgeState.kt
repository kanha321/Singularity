package com.kanhaji.singularity.service.bridge

import android.content.Context
import android.util.Log
import com.kanhaji.singularity.feature.audio.model.ActiveAudioRouteInfo
import com.kanhaji.singularity.feature.audio.model.LaptopAudioSink
import com.kanhaji.singularity.feature.media.MediaControlManager
import com.kanhaji.singularity.feature.media.model.MediaAction
import com.kanhaji.singularity.feature.media.model.MediaState
import com.kanhaji.singularity.service.AuthResultData
import com.kanhaji.singularity.service.PendingAuth
import kotlinx.coroutines.flow.MutableStateFlow
import org.json.JSONObject
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicReference

object AppBridgeState {
    private const val TAG = "SingularityBridgeState"
    private const val AUDIO_ROUTE_GRACE_MS = 3500L

    val connectionTracker = StreamConnectionTracker()
    val lastAudioRouteCommandAtMs = AtomicLong(0L)

    val currentAuthRequest = MutableStateFlow<PendingAuth?>(null)
    val pcLockState = MutableStateFlow<String>("disconnected")
    val pcLoginState = MutableStateFlow<Boolean>(false)
    val isPcConnected = MutableStateFlow<Boolean>(false)
    val isPhoneLocked = MutableStateFlow<Boolean>(false)
    val isCameraStreaming = MutableStateFlow<Boolean>(false)
    val isCameraMicActive = MutableStateFlow<Boolean>(false)
    val selectedCameraLens = MutableStateFlow<String>("main")
    val pendingCameraAction = AtomicReference<String?>(null)
    val pendingCameraLens = AtomicReference<String?>(null)
    val pendingMediaAction = AtomicReference<MediaAction?>(null)
    val currentMediaState = MutableStateFlow<MediaState?>(null)
    val currentPhoneMediaState = MutableStateFlow<MediaState?>(null)
    val pendingPhoneMediaAction = AtomicReference<MediaAction?>(null)
    val availableLaptopAudioSinks = MutableStateFlow<List<LaptopAudioSink>>(emptyList())
    val selectedAudioRoute = MutableStateFlow<String?>("phone")
    val activeAudioRoute = MutableStateFlow<ActiveAudioRouteInfo?>(null)
    val isListeningToLaptop = MutableStateFlow<Boolean>(false)
    val isLockingPc = MutableStateFlow<Boolean>(false)
    val pendingAudioRouteCommand = AtomicReference<JSONObject?>(null)
    val pendingUnlockRequest = AtomicBoolean(false)
    val pendingLockRequest = AtomicBoolean(false)
    val pendingLogoutRequest = AtomicBoolean(false)
    val pendingLoginRequest = AtomicBoolean(false)
    val pendingPhoneUnlockedSignal = AtomicBoolean(false)
    val pendingPowerAction = AtomicReference<String?>(null)
    val pendingOpenUrl = AtomicReference<String?>(null)
    val fileServerUrl = MutableStateFlow<String>("http://127.0.0.1:8920")
    val lanFileServerUrl = MutableStateFlow<String?>(null)
    val lastPacketReceivedMs = AtomicLong(0L); val activeConnections = AtomicInteger(0); val isActivityVisible = AtomicBoolean(false)

    fun resetPcDisconnected(context: Context? = null) {
        connectionTracker.reset()
        lastAudioRouteCommandAtMs.set(0L)
        com.kanhaji.singularity.feature.audio.route.AudioRoutePreferences.resetSessionRestore()
        if (!isPcConnected.value && pcLockState.value == "disconnected" && !isCameraStreaming.value && !isCameraMicActive.value) return
        Log.i(TAG, "Transitioning to DISCONNECTED state: resetting all PC values")
        isPcConnected.value = false
        pcLockState.value = "disconnected"
        pcLoginState.value = false
        isLockingPc.value = false
        currentAuthRequest.value = null
        pendingUnlockRequest.set(false)
        pendingLockRequest.set(false)
        pendingLogoutRequest.set(false)
        pendingLoginRequest.set(false)
        pendingPhoneUnlockedSignal.set(false)
        pendingPowerAction.set(null)
        pendingOpenUrl.set(null)
        isCameraStreaming.value = false
        isCameraMicActive.value = false
        pendingCameraAction.set(null)
        pendingCameraLens.set(null)
        pendingMediaAction.set(null)
        currentMediaState.value = null
        availableLaptopAudioSinks.value = emptyList()
        selectedAudioRoute.value = "phone"
        activeAudioRoute.value = null
        isListeningToLaptop.value = false
        pendingAudioRouteCommand.set(null)
        if (context != null) {
            MediaControlManager.getInstance(context).clearMedia()
        }
    }

    fun updateLockState(json: JSONObject) {
        val locked = json.optBoolean("locked", false)
        val loggedIn = json.optBoolean("logged_in", json.optBoolean("isLoggedIn", false))
        pcLockState.value = if (locked) "locked" else "unlocked"
        if (locked) {
            isLockingPc.value = false
        }
        pcLoginState.value = loggedIn
        val host = json.optString("file_server_host", "127.0.0.1")
        val port = json.optInt("file_server_port", 8920)
        val reported = "http://$host:$port"
        lanFileServerUrl.value = reported
        if (FileServerEndpointResolver.isLoopback(reported)) {
            fileServerUrl.value = reported
        } else if (!FileServerEndpointResolver.isLoopback(fileServerUrl.value)) {
            fileServerUrl.value = reported
        } else {
            fileServerUrl.value = "http://127.0.0.1:$port"
        }
        val mediaObj = json.optJSONObject("media")
        currentMediaState.value = if (mediaObj != null) MediaState.fromJson(mediaObj) else null

        val camActive = json.optBoolean("camera_active", false)
        isCameraStreaming.value = camActive
        val hasMic = json.optBoolean("camera_has_mic", camActive)
        isCameraMicActive.value = if (camActive) hasMic else false
        val lens = json.optString("camera_lens", "")
        if (camActive && lens.isNotEmpty()) {
            selectedCameraLens.value = lens
        }
    }

    fun requestPcUnlock() { pendingUnlockRequest.set(true) }
    fun markPhoneUnlocked() { pendingPhoneUnlockedSignal.set(true) }
    fun requestPcLock() {
        pendingLockRequest.set(true)
        isLockingPc.value = true
    }
    fun requestPcLogout() { pendingLogoutRequest.set(true) }
    fun requestPowerAction(action: String) { pendingPowerAction.set(action) }
    fun requestOpenUrlOnDesktop(url: String) { pendingOpenUrl.set(url) }
    fun requestStartCamera(lens: String = "main") { pendingCameraLens.set(lens); selectedCameraLens.value = lens; pendingCameraAction.set("start") }
    fun requestStopCamera() { pendingCameraAction.set("stop") }
    fun requestSwitchLens(lens: String) { selectedCameraLens.value = lens; pendingCameraLens.set(lens); pendingCameraAction.set("switch_lens") }

    fun setAudioRoute(sinkName: String?, nowMs: Long = System.currentTimeMillis()) {
        val target = sinkName ?: "phone"
        lastAudioRouteCommandAtMs.set(nowMs)
        selectedAudioRoute.value = target
        com.kanhaji.singularity.feature.audio.route.AudioRoutePreferences.saveRoute(target)
        isListeningToLaptop.value = (target == "singularity_phone_sink")
        val cmd = JSONObject().apply {
            put("action", "set_route")
            if (target != "phone") put("target_sink", target)
            put("laptop_to_phone", target == "singularity_phone_sink")
            put("low_latency", com.kanhaji.singularity.feature.audio.route.AudioRoutePreferences.isLowLatencyMode.value)
        }
        pendingAudioRouteCommand.set(cmd)
    }

    /**
     * Keeps selectedAudioRoute aligned with the daemon's live AudioWorker state so the UI
     * never reports a laptop speaker as active after the stream dies or is stopped externally.
     */
    fun reconcileDaemonPhoneAudioSink(
        hasField: Boolean,
        daemonPhoneSink: String?,
        nowMs: Long = System.currentTimeMillis()
    ) {
        if (!hasField) return
        if (pendingAudioRouteCommand.get() != null) return
        val lastCmdAt = lastAudioRouteCommandAtMs.get()
        if (lastCmdAt > 0L && (nowMs - lastCmdAt) < AUDIO_ROUTE_GRACE_MS) return

        when {
            daemonPhoneSink == "singularity_phone_sink" -> {
                if (selectedAudioRoute.value != "singularity_phone_sink") selectedAudioRoute.value = "singularity_phone_sink"
                if (!isListeningToLaptop.value) isListeningToLaptop.value = true
            }
            !daemonPhoneSink.isNullOrBlank() -> {
                if (selectedAudioRoute.value != daemonPhoneSink) selectedAudioRoute.value = daemonPhoneSink
                if (isListeningToLaptop.value) isListeningToLaptop.value = false
            }
            else -> {
                if (selectedAudioRoute.value != "phone") selectedAudioRoute.value = "phone"
                if (isListeningToLaptop.value) isListeningToLaptop.value = false
            }
        }
    }

    fun setSinkVolume(sinkName: String, volume: Int) {
        val cmd = JSONObject().apply {
            put("action", "set_volume")
            put("target_sink", sinkName)
            put("volume", volume.coerceIn(0, 150))
        }
        pendingAudioRouteCommand.set(cmd)
    }

    fun setSinkMute(sinkName: String, mute: Boolean) {
        val cmd = JSONObject().apply {
            put("action", "set_mute")
            put("target_sink", sinkName)
            put("mute", mute)
        }
        pendingAudioRouteCommand.set(cmd)
    }

    fun setLaptopToPhoneAudio(enabled: Boolean) {
        setAudioRoute(if (enabled) "singularity_phone_sink" else "phone")
    }
}
