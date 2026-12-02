package com.kanhaji.singularity.feature.monitor.data

import java.util.Locale

object MonitorFormatters {
    fun formatBytes(bytes: Long): String {
        val safe = bytes.coerceAtLeast(0L)
        return when {
            safe < 1024L -> "$safe B"
            safe < 1024L * 1024L -> String.format(Locale.US, "%.1f KB", safe / 1024.0)
            safe < 1024L * 1024L * 1024L -> String.format(Locale.US, "%.1f MB", safe / (1024.0 * 1024.0))
            else -> String.format(Locale.US, "%.2f GB", safe / (1024.0 * 1024.0 * 1024.0))
        }
    }

    fun formatUptime(uptimeSecs: Long): String {
        val secs = uptimeSecs.coerceAtLeast(0L)
        val days = secs / 86400L
        val hours = (secs % 86400L) / 3600L
        val mins = (secs % 3600L) / 60L
        val rem = secs % 60L
        return when {
            days > 0L -> "${days}d ${hours}h"
            hours > 0L -> "${hours}h ${mins}m"
            mins > 0L -> "${mins}m ${rem}s"
            else -> "${rem}s"
        }
    }

    /**
     * Converts daemon-provided 0-100% total CPU usage into either total machine scale (default)
     * or per-core htop/btop scale when `perCoreScale` is toggled on.
     */
    fun displayCpuPercent(totalCpuPercent: Float, coreCount: Int, perCoreScale: Boolean): Float {
        val factor = if (perCoreScale) coreCount.coerceAtLeast(1).toFloat() else 1f
        return (totalCpuPercent * factor).coerceAtLeast(0f)
    }

    fun formatCpuPercent(percent: Float): String = String.format(Locale.US, "%.1f%%", percent.coerceAtLeast(0f))

    fun stateSummary(stateCode: String): String = when (stateCode) {
        "R" -> "Running"
        "S" -> "Sleeping"
        "D" -> "Disk Wait"
        "Z" -> "Zombie"
        "T", "t" -> "Stopped"
        "I" -> "Idle"
        "X" -> "Exited"
        else -> stateCode
    }
}
