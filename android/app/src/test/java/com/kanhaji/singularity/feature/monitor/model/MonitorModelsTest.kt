package com.kanhaji.singularity.feature.monitor.model

import com.google.common.truth.Truth.assertThat
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Test

class MonitorModelsTest {

    @Test
    fun systemMonitorSnapshot_fromJson_parsesAllSystemAndProcessFields() {
        val procJson = JSONObject().apply {
            put("pid", 1088)
            put("ppid", 1)
            put("name", "singularity-daemon")
            put("cmdline", "/usr/bin/singularity-daemon --display wayland")
            put("user", "kanhaji")
            put("state", "S")
            put("cpu_percent", 3.5)
            put("rss_bytes", 32_000_000L)
            put("ram_percent", 0.2)
            put("threads", 14)
            put("nice", 0)
            put("is_kernel_thread", false)
            put("uptime_secs", 900L)
        }
        val coreJson = JSONObject().put("core_id", 0).put("usage_percent", 25.0)
        val snapJson = JSONObject().apply {
            put("timestamp_ms", 1700000000000L)
            put("hostname", "CelestialSepian")
            put("uptime_secs", 7200L)
            put("total_cpu_percent", 18.4)
            put("core_count", 16)
            put("cores", JSONArray().put(coreJson))
            put("used_ram_bytes", 8_000_000_000L)
            put("total_ram_bytes", 16_000_000_000L)
            put("available_ram_bytes", 8_000_000_000L)
            put("used_swap_bytes", 500_000_000L)
            put("total_swap_bytes", 4_000_000_000L)
            put("process_count", 1)
            put("processes", JSONArray().put(procJson))
        }

        val snap = SystemMonitorSnapshot.fromJson(snapJson)
        assertThat(snap.hostname).isEqualTo("CelestialSepian")
        assertThat(snap.totalCpuPercent).isWithin(0.01f).of(18.4f)
        assertThat(snap.ramUsageFraction).isWithin(0.001f).of(0.5f)
        assertThat(snap.swapUsageFraction).isWithin(0.001f).of(0.125f)
        assertThat(snap.cores).hasSize(1)
        assertThat(snap.processes).hasSize(1)
        assertThat(snap.processes[0].name).isEqualTo("singularity-daemon")
        assertThat(snap.processes[0].threads).isEqualTo(14)
    }

    @Test
    fun processDetail_fromJson_handlesNullableIoAndParentName() {
        val json = JSONObject().apply {
            put("pid", 555)
            put("parent_name", JSONObject.NULL)
            put("status_label", "Sleeping (Interruptible)")
            put("io_read_bytes", 4096L)
            put("io_write_bytes", JSONObject.NULL)
            put("pss_bytes", 1_048_576L)
            put("swap_bytes", 0L)
        }
        val detail = ProcessDetail.fromJson(json)
        assertThat(detail.pid).isEqualTo(555)
        assertThat(detail.parentName).isNull()
        assertThat(detail.ioReadBytes).isEqualTo(4096L)
        assertThat(detail.ioWriteBytes).isNull()
        assertThat(detail.pssBytes).isEqualTo(1_048_576L)
    }
}
