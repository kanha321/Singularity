package com.kanhaji.singularity.feature.monitor.data

import app.cash.turbine.test
import com.google.common.truth.Truth.assertThat
import com.kanhaji.singularity.feature.monitor.model.ProcessSignal
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Before
import org.junit.Test
import java.net.InetSocketAddress
import java.util.concurrent.CopyOnWriteArrayList

class SystemMonitorRepositoryTest {

    private data class RecordedRequest(val method: String, val pathWithQuery: String, val body: String)

    private lateinit var server: HttpServer
    private lateinit var baseUrl: String
    private val requests = CopyOnWriteArrayList<RecordedRequest>()

    @Before
    fun setUp() {
        requests.clear()
        server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/api/system/monitor/stream") { exchange ->
            requests.add(
                RecordedRequest(
                    exchange.requestMethod,
                    exchange.requestURI.toString(),
                    exchange.requestBody.readAllBytes().decodeToString()
                )
            )
            val line1 = """{"timestamp_ms":1000,"hostname":"arch","uptime_secs":10,"total_cpu_percent":12.5,"core_count":8,"cores":[],"used_ram_bytes":100,"total_ram_bytes":1000,"available_ram_bytes":900,"used_swap_bytes":0,"total_swap_bytes":0,"process_count":0,"processes":[]}"""
            val line2 = """{"timestamp_ms":2000,"hostname":"arch","uptime_secs":11,"total_cpu_percent":25.0,"core_count":8,"cores":[],"used_ram_bytes":200,"total_ram_bytes":1000,"available_ram_bytes":800,"used_swap_bytes":0,"total_swap_bytes":0,"process_count":0,"processes":[]}"""
            val bytes = "$line1\n$line2\n".toByteArray()
            exchange.responseHeaders.add("Content-Type", "application/x-ndjson")
            exchange.sendResponseHeaders(200, bytes.size.toLong())
            exchange.responseBody.use { it.write(bytes) }
        }
        server.createContext("/api/system/monitor/detail") { exchange ->
            requests.add(
                RecordedRequest(
                    exchange.requestMethod,
                    exchange.requestURI.toString(),
                    exchange.requestBody.readAllBytes().decodeToString()
                )
            )
            val bytes = """{"pid":123,"status_label":"Running"}""".toByteArray()
            exchange.responseHeaders.add("Content-Type", "application/json")
            exchange.sendResponseHeaders(200, bytes.size.toLong())
            exchange.responseBody.use { it.write(bytes) }
        }
        server.createContext("/api/system/monitor/signal") { exchange ->
            requests.add(
                RecordedRequest(
                    exchange.requestMethod,
                    exchange.requestURI.toString(),
                    exchange.requestBody.readAllBytes().decodeToString()
                )
            )
            val bytes = """{"ok":true,"pid":123}""".toByteArray()
            exchange.responseHeaders.add("Content-Type", "application/json")
            exchange.sendResponseHeaders(200, bytes.size.toLong())
            exchange.responseBody.use { it.write(bytes) }
        }
        server.start()
        baseUrl = "http://127.0.0.1:${server.address.port}"
    }

    @After
    fun tearDown() {
        server.stop(0)
    }

    @Test
    fun streamMonitor_emitsNdjsonSnapshotsAndStopsCleanly() = runTest {
        SystemMonitorRepository.streamMonitor(intervalMs = 1000L, baseUrlOverride = baseUrl).test {
            assertThat(awaitItem()).isEqualTo(MonitorStreamEvent.Connecting)
            val first = awaitItem() as MonitorStreamEvent.Data
            assertThat(first.snapshot.totalCpuPercent).isWithin(0.01f).of(12.5f)
            val second = awaitItem() as MonitorStreamEvent.Data
            assertThat(second.snapshot.totalCpuPercent).isWithin(0.01f).of(25.0f)
            cancelAndIgnoreRemainingEvents()
        }
        assertThat(requests.any { it.pathWithQuery == "/api/system/monitor/stream?interval_ms=1000" }).isTrue()
    }

    @Test
    fun fetchProcessDetail_and_sendProcessSignal_hitExpectedEndpoints() = runTest {
        val detail = SystemMonitorRepository.fetchProcessDetail(123, baseUrl).getOrThrow()
        assertThat(detail.statusLabel).isEqualTo("Running")

        val signalResult = SystemMonitorRepository.sendProcessSignal(123, ProcessSignal.TERM, baseUrl)
        assertThat(signalResult.isSuccess).isTrue()

        assertThat(requests).hasSize(2)
        assertThat(requests[0].method).isEqualTo("GET")
        assertThat(requests[0].pathWithQuery).isEqualTo("/api/system/monitor/detail?pid=123")
        assertThat(requests[1].method).isEqualTo("POST")
        assertThat(requests[1].pathWithQuery).isEqualTo("/api/system/monitor/signal")
        assertThat(requests[1].body).contains("\"term\"")
    }
}
