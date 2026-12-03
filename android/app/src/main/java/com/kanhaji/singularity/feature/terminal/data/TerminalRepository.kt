package com.kanhaji.singularity.feature.terminal.data

import android.util.Log
import com.kanhaji.singularity.feature.terminal.model.TerminalScreenCallbacks
import com.kanhaji.singularity.feature.terminal.model.TerminalSessionHandle
import com.kanhaji.singularity.feature.terminal.model.TerminalSessionInfo
import com.kanhaji.singularity.feature.terminal.model.TerminalWireFrame
import com.kanhaji.singularity.service.bridge.FileServerEndpointResolver
import com.termux.terminal.RemotePtyTransport
import com.termux.terminal.TerminalSession
import com.termux.terminal.TerminalSessionClient
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.OutputStream
import java.io.OutputStreamWriter
import java.net.HttpURLConnection
import java.net.InetSocketAddress
import java.net.Socket
import java.net.URL
import java.nio.charset.StandardCharsets
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

interface TerminalDataSource {
    suspend fun listSessions(baseUrlOverride: String? = null): Result<List<TerminalSessionInfo>>
    suspend fun createSession(
        title: String? = null,
        cols: Int = 80,
        rows: Int = 24,
        baseUrlOverride: String? = null
    ): Result<TerminalSessionInfo>
    suspend fun closeSession(sessionId: String, baseUrlOverride: String? = null): Result<Unit>
    fun openSessionHandle(sessionInfo: TerminalSessionInfo, baseUrlOverride: String? = null): TerminalSessionHandle
}

object TerminalRepository : TerminalDataSource {
    private const val TAG = "TerminalRepo"

    private fun resolveCandidateUrls(baseUrlOverride: String?): List<String> =
        FileServerEndpointResolver.candidateUrls(baseUrlOverride)

    override suspend fun listSessions(baseUrlOverride: String?): Result<List<TerminalSessionInfo>> =
        withContext(Dispatchers.IO) {
            val urls = resolveCandidateUrls(baseUrlOverride)
            var lastErr: Exception? = null
            for (baseUrl in urls) {
                var conn: HttpURLConnection? = null
                try {
                    conn = (URL("$baseUrl/api/terminal/sessions").openConnection() as HttpURLConnection).apply {
                        connectTimeout = FileServerEndpointResolver.connectTimeoutMs(baseUrl)
                        readTimeout = 3000
                        requestMethod = "GET"
                    }
                    if (conn.responseCode == 200) {
                        FileServerEndpointResolver.recordReachable(baseUrl, baseUrlOverride != null)
                        val raw = conn.inputStream.bufferedReader().readText()
                        val arr = JSONArray(raw)
                        val list = buildList(arr.length()) {
                            for (i in 0 until arr.length()) {
                                add(TerminalSessionInfo.fromJson(arr.getJSONObject(i)))
                            }
                        }
                        return@withContext Result.success(list)
                    }
                } catch (e: Exception) {
                    lastErr = e
                    Log.d(TAG, "listSessions failed on $baseUrl: ${e.message}")
                } finally {
                    runCatching { conn?.disconnect() }
                }
            }
            Result.failure(lastErr ?: IllegalStateException("Unable to reach Singularity terminal daemon"))
        }

    override suspend fun createSession(
        title: String?,
        cols: Int,
        rows: Int,
        baseUrlOverride: String?
    ): Result<TerminalSessionInfo> = withContext(Dispatchers.IO) {
        val urls = resolveCandidateUrls(baseUrlOverride)
        var lastErr: Exception? = null
        val payload = JSONObject().apply {
            if (!title.isNullOrBlank()) put("title", title)
            put("cols", cols)
            put("rows", rows)
        }.toString()

        for (baseUrl in urls) {
            var conn: HttpURLConnection? = null
            try {
                conn = (URL("$baseUrl/api/terminal/create").openConnection() as HttpURLConnection).apply {
                    connectTimeout = FileServerEndpointResolver.connectTimeoutMs(baseUrl)
                    readTimeout = 4000
                    requestMethod = "POST"
                    doOutput = true
                    setRequestProperty("Content-Type", "application/json")
                }
                OutputStreamWriter(conn.outputStream, StandardCharsets.UTF_8).use {
                    it.write(payload)
                    it.flush()
                }
                if (conn.responseCode == 200) {
                    FileServerEndpointResolver.recordReachable(baseUrl, baseUrlOverride != null)
                    val raw = conn.inputStream.bufferedReader().readText()
                    return@withContext Result.success(TerminalSessionInfo.fromJson(JSONObject(raw)))
                }
            } catch (e: Exception) {
                lastErr = e
                Log.d(TAG, "createSession failed on $baseUrl: ${e.message}")
            } finally {
                runCatching { conn?.disconnect() }
            }
        }
        Result.failure(lastErr ?: IllegalStateException("Failed to create PC terminal session"))
    }

    override suspend fun closeSession(sessionId: String, baseUrlOverride: String?): Result<Unit> =
        withContext(Dispatchers.IO) {
            val urls = resolveCandidateUrls(baseUrlOverride)
            var lastErr: Exception? = null
            val payload = JSONObject().put("id", sessionId).toString()

            for (baseUrl in urls) {
                var conn: HttpURLConnection? = null
                try {
                    conn = (URL("$baseUrl/api/terminal/close").openConnection() as HttpURLConnection).apply {
                        connectTimeout = FileServerEndpointResolver.connectTimeoutMs(baseUrl)
                        readTimeout = 3000
                        requestMethod = "POST"
                        doOutput = true
                        setRequestProperty("Content-Type", "application/json")
                    }
                    OutputStreamWriter(conn.outputStream, StandardCharsets.UTF_8).use {
                        it.write(payload)
                        it.flush()
                    }
                    val code = conn.responseCode
                    if (code == 200 || code == 404) {
                        return@withContext Result.success(Unit)
                    }
                } catch (e: Exception) {
                    lastErr = e
                    Log.d(TAG, "closeSession failed on $baseUrl: ${e.message}")
                } finally {
                    runCatching { conn?.disconnect() }
                }
            }
            Result.failure(lastErr ?: IllegalStateException("Failed to close terminal session"))
        }

    override fun openSessionHandle(
        sessionInfo: TerminalSessionInfo,
        baseUrlOverride: String?
    ): TerminalSessionHandle = AndroidLiveTerminalHandle(
        initialInfo = sessionInfo,
        candidateUrls = resolveCandidateUrls(baseUrlOverride),
        updateCachedUrl = { url -> FileServerEndpointResolver.recordReachable(url, baseUrlOverride != null) }
    )
}

private class AndroidLiveTerminalHandle(
    initialInfo: TerminalSessionInfo,
    private val candidateUrls: List<String>,
    private val updateCachedUrl: (String) -> Unit
) : TerminalSessionHandle, RemotePtyTransport {

    override val sessionId: String = initialInfo.id

    private val _title = MutableStateFlow(initialInfo.title.ifBlank { "Shell" })
    override val title: StateFlow<String> = _title.asStateFlow()

    private val _isRunning = MutableStateFlow(!initialInfo.exited)
    override val isRunning: StateFlow<Boolean> = _isRunning.asStateFlow()

    private val _exitCode = MutableStateFlow(initialInfo.exitCode)
    override val exitCode: StateFlow<Int?> = _exitCode.asStateFlow()

    private val screenCallbacksRef = AtomicReference<TerminalScreenCallbacks?>(null)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val writeQueue = LinkedBlockingQueue<ByteArray>(512)
    private val closed = AtomicBoolean(false)
    private val socketRef = AtomicReference<Socket?>(null)
    private val outStreamRef = AtomicReference<OutputStream?>(null)

    @Volatile
    private var lastResize: IntArray = intArrayOf(initialInfo.cols.coerceAtLeast(20), initialInfo.rows.coerceAtLeast(10), 0, 0)

    private val sessionClient = object : TerminalSessionClient {
        override fun onTextChanged(changedSession: TerminalSession) {
            screenCallbacksRef.get()?.onScreenUpdated()
        }

        override fun onTitleChanged(changedSession: TerminalSession) {
            val next = changedSession.title?.takeIf { it.isNotBlank() } ?: return
            _title.value = next
        }

        override fun onSessionFinished(finishedSession: TerminalSession) {
            _isRunning.value = false
            _exitCode.value = finishedSession.exitStatus
            screenCallbacksRef.get()?.onScreenUpdated()
        }

        override fun onCopyTextToClipboard(session: TerminalSession, text: String) {
            if (!text.isNullOrEmpty()) screenCallbacksRef.get()?.onCopyToClipboard(text)
        }

        override fun onPasteTextFromClipboard(session: TerminalSession?) {
            screenCallbacksRef.get()?.onPasteFromClipboard()
        }

        override fun onBell(session: TerminalSession) {
            screenCallbacksRef.get()?.onBell()
        }

        override fun onColorsChanged(session: TerminalSession) {
            screenCallbacksRef.get()?.onScreenUpdated()
        }

        override fun onTerminalCursorStateChange(state: Boolean) {
            screenCallbacksRef.get()?.onScreenUpdated()
        }

        override fun setTerminalShellPid(session: TerminalSession, pid: Int) = Unit
        override fun getTerminalCursorStyle(): Int? = null

        override fun logError(tag: String, message: String) { Log.e(tag, message) }
        override fun logWarn(tag: String, message: String) { Log.w(tag, message) }
        override fun logInfo(tag: String, message: String) { Log.i(tag, message) }
        override fun logDebug(tag: String, message: String) = Unit
        override fun logVerbose(tag: String, message: String) = Unit
        override fun logStackTraceWithMessage(tag: String, message: String, e: Exception) { Log.e(tag, message, e) }
        override fun logStackTrace(tag: String, e: Exception) { Log.e(tag, "error", e) }
    }

    private val termuxSession = TerminalSession(
        _title.value,
        2000,
        sessionClient,
        this
    )

    init {
        startReaderAndWriter()
    }

    private fun startReaderAndWriter() {
        scope.launch {
            runCatching {
                val (socket, baseUrl, bufferedIn) = openDuplexConnection() ?: run {
                    if (!closed.get()) _isRunning.value = false
                    return@launch
                }
                updateCachedUrl(baseUrl)
                socketRef.set(socket)
                outStreamRef.set(socket.getOutputStream())

                // Launch writer coroutine tied to this connection
                val writerJob = launch {
                    val out = socket.getOutputStream()
                    // Flush current known dimensions first
                    val dim = lastResize
                    out.write(TerminalFrameCodec.encodeResize(dim[0], dim[1], dim[2], dim[3]))
                    out.flush()
                    while (isActive && !closed.get()) {
                        val frameBytes = writeQueue.take()
                        if (frameBytes.isEmpty()) break
                        out.write(frameBytes)
                        out.flush()
                    }
                }

                try {
                    while (isActive && !closed.get()) {
                        val frame = TerminalFrameCodec.readNextFrame(bufferedIn) ?: break
                        when (frame) {
                            is TerminalWireFrame.Data -> {
                                termuxSession.enqueueRemoteOutput(frame.bytes, 0, frame.bytes.size)
                            }
                            is TerminalWireFrame.Exit -> {
                                _exitCode.value = frame.code
                                _isRunning.value = false
                                termuxSession.notifyRemoteExited(frame.code)
                                break
                            }
                            is TerminalWireFrame.Resize, is TerminalWireFrame.Signal -> Unit
                        }
                    }
                } finally {
                    writerJob.cancel()
                    writeQueue.offer(ByteArray(0))
                    outStreamRef.set(null)
                    runCatching { socket.close() }
                }
            }.onFailure { err ->
                if (!closed.get()) {
                    Log.d("TerminalHandle", "Stream ended for $sessionId: ${err.message}")
                    _isRunning.value = false
                }
            }
        }
    }

    private fun openDuplexConnection(): Triple<Socket, String, BufferedInputStream>? {
        val dim = lastResize
        for (baseUrl in candidateUrls) {
            if (closed.get()) return null
            var socket: Socket? = null
            try {
                val parsed = URL(baseUrl)
                val host = parsed.host
                val port = if (parsed.port > 0) parsed.port else 8920
                socket = Socket().apply {
                    tcpNoDelay = true
                    connect(InetSocketAddress(host, port), FileServerEndpointResolver.connectTimeoutMs(baseUrl))
                }
                val path = "/api/terminal/attach?id=$sessionId&cols=${dim[0]}&rows=${dim[1]}&xpix=${dim[2]}&ypix=${dim[3]}"
                val handshake = buildString {
                    append("GET ").append(path).append(" HTTP/1.1\r\n")
                    append("Host: ").append(host).append(':').append(port).append("\r\n")
                    append("Upgrade: singularity-pty\r\n")
                    append("Connection: Upgrade\r\n\r\n")
                }
                val out = socket.getOutputStream()
                out.write(handshake.toByteArray(StandardCharsets.US_ASCII))
                out.flush()

                val input = BufferedInputStream(socket.getInputStream(), 16384)
                val statusHeader = readHttpHeader(input)
                if (statusHeader.startsWith("HTTP/1.1 101")) {
                    return Triple(socket, baseUrl, input)
                }
                runCatching { socket.close() }
            } catch (e: Exception) {
                runCatching { socket?.close() }
                Log.d("TerminalHandle", "Attach failed on $baseUrl: ${e.message}")
            }
        }
        return null
    }

    private fun readHttpHeader(input: BufferedInputStream): String {
        val headerBytes = ByteArrayOutputStream(256)
        var state = 0
        while (headerBytes.size() < 8192) {
            val b = input.read()
            if (b < 0) break
            headerBytes.write(b)
            state = when (state) {
                0 -> if (b == '\r'.code) 1 else 0
                1 -> if (b == '\n'.code) 2 else if (b == '\r'.code) 1 else 0
                2 -> if (b == '\r'.code) 3 else 0
                3 -> if (b == '\n'.code) break else if (b == '\r'.code) 1 else 0
                else -> 0
            }
        }
        return headerBytes.toString(StandardCharsets.US_ASCII.name())
    }

    override fun attachScreenCallbacks(callbacks: TerminalScreenCallbacks?) {
        screenCallbacksRef.set(callbacks)
    }

    override fun sendInput(data: ByteArray, offset: Int, count: Int) {
        if (closed.get() || count <= 0) return
        writeQueue.offer(TerminalFrameCodec.encodeData(data, offset, count))
    }

    override fun sendResize(cols: Int, rows: Int, xpix: Int, ypix: Int) {
        lastResize = intArrayOf(cols, rows, xpix, ypix)
        if (closed.get()) return
        writeQueue.offer(TerminalFrameCodec.encodeResize(cols, rows, xpix, ypix))
    }

    override fun writeBytes(bytes: ByteArray) {
        sendInput(bytes, 0, bytes.size)
    }

    override fun writeText(text: String) {
        val bytes = text.toByteArray(StandardCharsets.UTF_8)
        sendInput(bytes, 0, bytes.size)
    }

    override fun sendSignal(sig: Int) {
        if (closed.get()) return
        writeQueue.offer(TerminalFrameCodec.encodeSignal(sig))
    }

    override fun resize(cols: Int, rows: Int, xpix: Int, ypix: Int) {
        termuxSession.updateSize(cols, rows, if (cols > 0) xpix / cols else 0, if (rows > 0) ypix / rows else 0)
    }

    override fun pasteText(text: String) {
        if (text.isEmpty()) return
        val emu = termuxSession.emulator
        if (emu != null) {
            emu.paste(text)
        } else {
            writeText(text)
        }
    }

    override fun androidTerminalSession(): TerminalSession = termuxSession

    override fun close() {
        detach()
    }

    override fun detach() {
        if (closed.compareAndSet(false, true)) {
            screenCallbacksRef.set(null)
            writeQueue.clear()
            writeQueue.offer(ByteArray(0))
            runCatching { socketRef.getAndSet(null)?.close() }
            scope.cancel()
        }
    }
}
