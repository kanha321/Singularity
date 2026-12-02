package com.kanhaji.singularity.feature.monitor.data

import android.util.Log
import com.kanhaji.singularity.feature.monitor.model.ProcessDetail
import com.kanhaji.singularity.feature.monitor.model.ProcessSignal
import com.kanhaji.singularity.feature.monitor.model.SystemMonitorSnapshot
import com.kanhaji.singularity.service.AppBridgeService
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.isActive
import kotlinx.coroutines.job
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.OutputStreamWriter
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.atomic.AtomicReference

interface MonitorDataSource {
    fun streamMonitor(intervalMs: Long = 1000L, baseUrlOverride: String? = null): Flow<MonitorStreamEvent>
    suspend fun fetchProcessDetail(pid: Int, baseUrlOverride: String? = null): Result<ProcessDetail>
    suspend fun sendProcessSignal(pid: Int, signal: ProcessSignal, baseUrlOverride: String? = null): Result<Unit>
}

sealed interface MonitorStreamEvent {
    data object Connecting : MonitorStreamEvent
    data class Data(val snapshot: SystemMonitorSnapshot) : MonitorStreamEvent
    data class Error(val message: String) : MonitorStreamEvent
}

object SystemMonitorRepository : MonitorDataSource {
    private const val TAG = "SystemMonitorRepo"

    private fun resolveCandidateUrls(baseUrlOverride: String?): List<String> {
        if (!baseUrlOverride.isNullOrBlank()) return listOf(baseUrlOverride)
        return listOfNotNull(
            AppBridgeService.fileServerUrl.value,
            "http://127.0.0.1:8920",
            "http://localhost:8920"
        ).distinct()
    }

    override fun streamMonitor(
        intervalMs: Long,
        baseUrlOverride: String?
    ): Flow<MonitorStreamEvent> = flow {
        emit(MonitorStreamEvent.Connecting)
        val candidates = resolveCandidateUrls(baseUrlOverride)
        val activeConn = AtomicReference<HttpURLConnection?>(null)
        val cancelHook = currentCoroutineContext().job.invokeOnCompletion {
            runCatching { activeConn.getAndSet(null)?.disconnect() }
        }
        try {
            while (currentCoroutineContext().isActive) {
                var receivedAny = false
                for (baseUrl in candidates) {
                    if (!currentCoroutineContext().isActive) break
                    var conn: HttpURLConnection? = null
                    try {
                        val url = URL("$baseUrl/api/system/monitor/stream?interval_ms=$intervalMs")
                        conn = (url.openConnection() as HttpURLConnection).apply {
                            connectTimeout = 3000
                            readTimeout = 5000
                            requestMethod = "GET"
                        }
                        activeConn.set(conn)
                        if (conn.responseCode == 200) {
                            if (baseUrlOverride == null) AppBridgeService.fileServerUrl.value = baseUrl
                            conn.inputStream.bufferedReader().use { reader ->
                                while (currentCoroutineContext().isActive) {
                                    val line = reader.readLine() ?: break
                                    if (line.isBlank()) continue
                                    val snap = SystemMonitorSnapshot.fromJson(JSONObject(line))
                                    emit(MonitorStreamEvent.Data(snap))
                                    receivedAny = true
                                }
                            }
                        }
                    } catch (e: Exception) {
                        if (currentCoroutineContext().isActive) {
                            Log.d(TAG, "streamMonitor on $baseUrl ended: ${e.message}")
                        }
                    } finally {
                        activeConn.compareAndSet(conn, null)
                        runCatching { conn?.disconnect() }
                    }
                    if (receivedAny) break
                }
                if (!receivedAny && currentCoroutineContext().isActive) {
                    emit(MonitorStreamEvent.Error("Unable to reach PC monitor stream"))
                }
                if (currentCoroutineContext().isActive) {
                    delay(1000L)
                }
            }
        } finally {
            cancelHook.dispose()
            runCatching { activeConn.getAndSet(null)?.disconnect() }
        }
    }.flowOn(Dispatchers.IO)

    override suspend fun fetchProcessDetail(
        pid: Int,
        baseUrlOverride: String?
    ): Result<ProcessDetail> = withContext(Dispatchers.IO) {
        for (baseUrl in resolveCandidateUrls(baseUrlOverride)) {
            var conn: HttpURLConnection? = null
            try {
                conn = (URL("$baseUrl/api/system/monitor/detail?pid=$pid").openConnection() as HttpURLConnection).apply {
                    connectTimeout = 2000
                    readTimeout = 3000
                    requestMethod = "GET"
                }
                if (conn.responseCode == 200) {
                    val text = conn.inputStream.bufferedReader().readText()
                    return@withContext Result.success(ProcessDetail.fromJson(JSONObject(text)))
                }
            } catch (e: Exception) {
                Log.d(TAG, "fetchProcessDetail($pid) on $baseUrl failed: ${e.message}")
            } finally {
                conn?.disconnect()
            }
        }
        Result.failure(IllegalStateException("Process $pid details unavailable"))
    }

    override suspend fun sendProcessSignal(
        pid: Int,
        signal: ProcessSignal,
        baseUrlOverride: String?
    ): Result<Unit> = withContext(Dispatchers.IO) {
        val payload = JSONObject().apply {
            put("pid", pid)
            put("signal", signal.wireValue)
        }.toString()
        var lastErr = "Signal request failed"
        for (baseUrl in resolveCandidateUrls(baseUrlOverride)) {
            var conn: HttpURLConnection? = null
            try {
                conn = (URL("$baseUrl/api/system/monitor/signal").openConnection() as HttpURLConnection).apply {
                    connectTimeout = 2000
                    readTimeout = 3000
                    requestMethod = "POST"
                    doOutput = true
                    setRequestProperty("Content-Type", "application/json")
                }
                OutputStreamWriter(conn.outputStream).use { it.write(payload) }
                if (conn.responseCode in 200..299) {
                    return@withContext Result.success(Unit)
                }
                val errText = conn.errorStream?.bufferedReader()?.readText().orEmpty()
                if (errText.isNotBlank()) lastErr = runCatching { JSONObject(errText).optString("error", errText) }.getOrDefault(errText)
            } catch (e: Exception) {
                lastErr = e.message ?: lastErr
            } finally {
                conn?.disconnect()
            }
        }
        Result.failure(IllegalStateException(lastErr))
    }
}
