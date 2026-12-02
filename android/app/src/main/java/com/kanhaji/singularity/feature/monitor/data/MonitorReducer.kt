package com.kanhaji.singularity.feature.monitor.data

import com.kanhaji.singularity.feature.monitor.model.MonitorSortField
import com.kanhaji.singularity.feature.monitor.model.MonitorSortOrder
import com.kanhaji.singularity.feature.monitor.model.MonitorUiOptions
import com.kanhaji.singularity.feature.monitor.model.ProcessSample

object MonitorReducer {
    fun appendHistory(history: List<Float>, nextValue: Float, maxSamples: Int = 60): List<Float> {
        val combined = history + nextValue.coerceAtLeast(0f)
        return if (combined.size > maxSamples) combined.takeLast(maxSamples) else combined
    }

    fun applyFilters(
        processes: List<ProcessSample>,
        options: MonitorUiOptions
    ): List<ProcessSample> {
        val preFiltered = processes.filter { proc ->
            options.showKernelThreads || !proc.isKernelThread
        }
        val grouped = if (options.groupByApp) aggregateByParentApp(preFiltered) else preFiltered
        val query = options.searchQuery.trim().lowercase()
        return if (query.isEmpty()) {
            grouped
        } else {
            grouped.filter { p ->
                p.name.lowercase().contains(query) ||
                    p.cmdline.lowercase().contains(query) ||
                    p.user.lowercase().contains(query) ||
                    p.pid.toString().contains(query)
            }
        }
    }

    fun sortProcesses(
        processes: List<ProcessSample>,
        options: MonitorUiOptions
    ): List<ProcessSample> {
        val comparator = when (options.sortField) {
            MonitorSortField.CPU -> compareBy<ProcessSample> { it.cpuPercent }.thenBy { it.rssBytes }.thenBy { it.pid }
            MonitorSortField.RAM -> compareBy<ProcessSample> { it.rssBytes }.thenBy { it.cpuPercent }.thenBy { it.pid }
            MonitorSortField.PID -> compareBy<ProcessSample> { it.pid }
            MonitorSortField.NAME -> compareBy<ProcessSample> { it.name.lowercase() }.thenBy { it.pid }
        }
        return if (options.sortOrder == MonitorSortOrder.DESC) {
            processes.sortedWith(comparator.reversed())
        } else {
            processes.sortedWith(comparator)
        }
    }

    fun filterAndSort(
        processes: List<ProcessSample>,
        options: MonitorUiOptions
    ): List<ProcessSample> = sortProcesses(applyFilters(processes, options), options)

    /**
     * Rolls child process CPU/RAM usage into direct parent processes (btop proc_aggregate style)
     * excluding PID 1/systemd and kthreadd (PID 2) so desktop applications don't all collapse into init.
     */
    fun aggregateByParentApp(processes: List<ProcessSample>): List<ProcessSample> {
        val byPid = processes.associateBy { it.pid }
        val topParentCache = HashMap<Int, Int>(processes.size)

        fun resolveGroupRoot(pid: Int): Int {
            topParentCache[pid]?.let { return it }
            var cur = pid
            val visited = HashSet<Int>()
            while (visited.add(cur)) {
                val proc = byPid[cur] ?: break
                val parentPid = proc.ppid
                if (parentPid <= 2 || parentPid == cur || !byPid.containsKey(parentPid)) {
                    topParentCache[pid] = cur
                    return cur
                }
                val parentProc = byPid[parentPid]!!
                if (parentProc.name == "systemd" || parentProc.name.startsWith("systemd")) {
                    topParentCache[pid] = cur
                    return cur
                }
                cur = parentPid
            }
            topParentCache[pid] = cur
            return cur
        }

        val groups = LinkedHashMap<Int, MutableList<ProcessSample>>()
        for (proc in processes) {
            val rootPid = resolveGroupRoot(proc.pid)
            groups.getOrPut(rootPid) { mutableListOf() }.add(proc)
        }
        return groups.mapNotNull { (rootPid, members) ->
            val root = byPid[rootPid] ?: members.first()
            if (members.size == 1) {
                root
            } else {
                root.copy(
                    cpuPercent = members.sumOf { it.cpuPercent.toDouble() }.toFloat(),
                    rssBytes = members.sumOf { it.rssBytes },
                    ramPercent = members.sumOf { it.ramPercent.toDouble() }.toFloat(),
                    threads = members.sumOf { it.threads },
                    childCount = members.size - 1
                )
            }
        }
    }

    /**
     * Keeps frozen row order during Pause while updating metrics for living processes
     * and flagging exited processes as Dead ('X') matching btop pause_proc_list behavior.
     */
    fun reconcilePausedList(
        frozen: List<ProcessSample>,
        latest: List<ProcessSample>
    ): List<ProcessSample> {
        val latestByPid = latest.associateBy { it.pid }
        return frozen.map { prev ->
            val updated = latestByPid[prev.pid]
            updated?.copy(childCount = prev.childCount)
                ?: prev.copy(state = "X", cpuPercent = 0f, rssBytes = 0L, ramPercent = 0f)
        }
    }

    /**
     * Preserves exact row positions while a process card is expanded so 1s metric changes
     * never jump the inspected card out of view, keeping metrics live and flagging an
     * exited expanded process rather than vanishing it.
     */
    fun reconcileLockedOrder(
        lockedOrder: List<ProcessSample>,
        freshFiltered: List<ProcessSample>,
        expandedPid: Int?
    ): List<ProcessSample> {
        val freshByPid = freshFiltered.associateBy { it.pid }
        return lockedOrder.mapNotNull { prev ->
            freshByPid[prev.pid] ?: if (prev.pid == expandedPid) {
                prev.copy(state = "X", cpuPercent = 0f, rssBytes = 0L, ramPercent = 0f)
            } else {
                null
            }
        }
    }
}
