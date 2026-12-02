package com.kanhaji.singularity.feature.monitor.model

import androidx.compose.runtime.Immutable
import org.json.JSONObject

enum class ProcessSignal(val wireValue: String, val label: String) {
    TERM("term", "Terminate (SIGTERM)"),
    KILL("kill", "Force Kill (SIGKILL)"),
    STOP("stop", "Pause (SIGSTOP)"),
    CONT("cont", "Resume (SIGCONT)")
}

enum class MonitorSortField(val label: String) {
    CPU("CPU %"),
    RAM("RAM"),
    PID("PID"),
    NAME("Name")
}

enum class MonitorSortOrder { DESC, ASC }

@Immutable
data class CoreCpuSample(
    val coreId: Int,
    val usagePercent: Float
) {
    companion object {
        fun fromJson(json: JSONObject): CoreCpuSample = CoreCpuSample(
            coreId = json.optInt("core_id", 0),
            usagePercent = json.optDouble("usage_percent", 0.0).toFloat()
        )
    }
}

@Immutable
data class ProcessSample(
    val pid: Int,
    val ppid: Int,
    val name: String,
    val cmdline: String,
    val user: String,
    val state: String,
    val cpuPercent: Float,
    val rssBytes: Long,
    val ramPercent: Float,
    val threads: Int,
    val nice: Int,
    val isKernelThread: Boolean,
    val uptimeSecs: Long,
    val childCount: Int = 0
) {
    val isDead: Boolean get() = state == "X"

    companion object {
        fun fromJson(json: JSONObject): ProcessSample = ProcessSample(
            pid = json.optInt("pid", 0),
            ppid = json.optInt("ppid", 0),
            name = json.optString("name", ""),
            cmdline = json.optString("cmdline", ""),
            user = json.optString("user", ""),
            state = json.optString("state", "?"),
            cpuPercent = json.optDouble("cpu_percent", 0.0).toFloat(),
            rssBytes = json.optLong("rss_bytes", 0L),
            ramPercent = json.optDouble("ram_percent", 0.0).toFloat(),
            threads = json.optInt("threads", 1),
            nice = json.optInt("nice", 0),
            isKernelThread = json.optBoolean("is_kernel_thread", false),
            uptimeSecs = json.optLong("uptime_secs", 0L)
        )
    }
}

@Immutable
data class SystemMonitorSnapshot(
    val timestampMs: Long,
    val hostname: String,
    val uptimeSecs: Long,
    val totalCpuPercent: Float,
    val coreCount: Int,
    val cores: List<CoreCpuSample>,
    val usedRamBytes: Long,
    val totalRamBytes: Long,
    val availableRamBytes: Long,
    val usedSwapBytes: Long,
    val totalSwapBytes: Long,
    val processCount: Int,
    val processes: List<ProcessSample>
) {
    val ramUsageFraction: Float
        get() = if (totalRamBytes > 0L) (usedRamBytes.toFloat() / totalRamBytes.toFloat()).coerceIn(0f, 1f) else 0f

    val swapUsageFraction: Float
        get() = if (totalSwapBytes > 0L) (usedSwapBytes.toFloat() / totalSwapBytes.toFloat()).coerceIn(0f, 1f) else 0f

    companion object {
        fun fromJson(json: JSONObject): SystemMonitorSnapshot {
            val coresArr = json.optJSONArray("cores")
            val cores = buildList {
                if (coresArr != null) {
                    for (i in 0 until coresArr.length()) {
                        coresArr.optJSONObject(i)?.let { add(CoreCpuSample.fromJson(it)) }
                    }
                }
            }
            val procsArr = json.optJSONArray("processes")
            val processes = buildList {
                if (procsArr != null) {
                    for (i in 0 until procsArr.length()) {
                        procsArr.optJSONObject(i)?.let { add(ProcessSample.fromJson(it)) }
                    }
                }
            }
            return SystemMonitorSnapshot(
                timestampMs = json.optLong("timestamp_ms", 0L),
                hostname = json.optString("hostname", "Linux Host"),
                uptimeSecs = json.optLong("uptime_secs", 0L),
                totalCpuPercent = json.optDouble("total_cpu_percent", 0.0).toFloat(),
                coreCount = json.optInt("core_count", 1).coerceAtLeast(1),
                cores = cores,
                usedRamBytes = json.optLong("used_ram_bytes", 0L),
                totalRamBytes = json.optLong("total_ram_bytes", 0L),
                availableRamBytes = json.optLong("available_ram_bytes", 0L),
                usedSwapBytes = json.optLong("used_swap_bytes", 0L),
                totalSwapBytes = json.optLong("total_swap_bytes", 0L),
                processCount = json.optInt("process_count", processes.size),
                processes = processes
            )
        }
    }
}

@Immutable
data class ProcessDetail(
    val pid: Int,
    val parentName: String?,
    val statusLabel: String,
    val ioReadBytes: Long?,
    val ioWriteBytes: Long?,
    val pssBytes: Long?,
    val swapBytes: Long?
) {
    companion object {
        fun fromJson(json: JSONObject): ProcessDetail = ProcessDetail(
            pid = json.optInt("pid", 0),
            parentName = json.optString("parent_name", "").takeIf { it.isNotEmpty() && !json.isNull("parent_name") },
            statusLabel = json.optString("status_label", "Unknown"),
            ioReadBytes = if (json.has("io_read_bytes") && !json.isNull("io_read_bytes")) json.optLong("io_read_bytes") else null,
            ioWriteBytes = if (json.has("io_write_bytes") && !json.isNull("io_write_bytes")) json.optLong("io_write_bytes") else null,
            pssBytes = if (json.has("pss_bytes") && !json.isNull("pss_bytes")) json.optLong("pss_bytes") else null,
            swapBytes = if (json.has("swap_bytes") && !json.isNull("swap_bytes")) json.optLong("swap_bytes") else null
        )
    }
}

@Immutable
data class MonitorUiOptions(
    val sortField: MonitorSortField = MonitorSortField.CPU,
    val sortOrder: MonitorSortOrder = MonitorSortOrder.DESC,
    val searchQuery: String = "",
    val showKernelThreads: Boolean = false,
    val perCoreScale: Boolean = false,
    val groupByApp: Boolean = false,
    val isPaused: Boolean = false
)

@Immutable
data class FloatSeries(val values: List<Float> = emptyList()) {
    companion object {
        val Empty = FloatSeries()
    }
}

@Immutable
data class MonitorUiState(
    val snapshot: SystemMonitorSnapshot? = null,
    val processes: List<ProcessSample> = emptyList(),
    val cpuHistory: FloatSeries = FloatSeries.Empty,
    val ramHistory: FloatSeries = FloatSeries.Empty,
    val options: MonitorUiOptions = MonitorUiOptions(),
    val expandedPid: Int? = null,
    val expandedDetail: ProcessDetail? = null,
    val expandedCpuHistory: FloatSeries = FloatSeries.Empty,
    val isOrderLocked: Boolean = false,
    val streamError: String? = null
)
