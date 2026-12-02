package com.kanhaji.singularity.feature.monitor.data

import com.google.common.truth.Truth.assertThat
import com.kanhaji.singularity.feature.monitor.model.MonitorSortField
import com.kanhaji.singularity.feature.monitor.model.MonitorSortOrder
import com.kanhaji.singularity.feature.monitor.model.MonitorUiOptions
import com.kanhaji.singularity.feature.monitor.model.ProcessSample
import org.junit.Test

class MonitorReducerTest {

    private fun sample(
        pid: Int,
        ppid: Int = 1,
        name: String = "proc-$pid",
        cpu: Float = 1f,
        rssMb: Long = 100L,
        kernel: Boolean = false,
        user: String = "kanhaji",
        cmdline: String = name
    ) = ProcessSample(
        pid = pid, ppid = ppid, name = name, cmdline = cmdline, user = user,
        state = "S", cpuPercent = cpu, rssBytes = rssMb * 1024L * 1024L,
        ramPercent = 1f, threads = 2, nice = 0, isKernelThread = kernel, uptimeSecs = 60L
    )

    @Test
    fun displayCpuPercent_defaultsToTotalCpuAndScalesWhenPerCoreEnabled() {
        assertThat(MonitorFormatters.displayCpuPercent(12.5f, coreCount = 16, perCoreScale = false))
            .isWithin(0.01f).of(12.5f)
        assertThat(MonitorFormatters.displayCpuPercent(12.5f, coreCount = 16, perCoreScale = true))
            .isWithin(0.01f).of(200.0f)
    }

    @Test
    fun filterAndSort_hidesKernelThreadsByDefaultAndMatchesQuery() {
        val procs = listOf(
            sample(2, ppid = 0, name = "kthreadd", kernel = true, cpu = 5f),
            sample(100, name = "firefox", cpu = 12f, rssMb = 900, cmdline = "/usr/lib/firefox/firefox"),
            sample(200, name = "cargo", cpu = 30f, rssMb = 400, cmdline = "cargo build --release")
        )
        val defaultRes = MonitorReducer.filterAndSort(procs, MonitorUiOptions())
        assertThat(defaultRes.map { it.pid }).containsExactly(200, 100).inOrder()

        val searched = MonitorReducer.filterAndSort(
            procs,
            MonitorUiOptions(searchQuery = "firefox", showKernelThreads = true)
        )
        assertThat(searched.map { it.pid }).containsExactly(100)
    }

    @Test
    fun filterAndSort_sortsByRamDescendingAndNameAscending() {
        val procs = listOf(
            sample(1, name = "zsh", cpu = 1f, rssMb = 20),
            sample(2, name = "alacritty", cpu = 2f, rssMb = 250)
        )
        val byRam = MonitorReducer.filterAndSort(procs, MonitorUiOptions(sortField = MonitorSortField.RAM))
        assertThat(byRam.map { it.pid }).containsExactly(2, 1).inOrder()

        val byNameAsc = MonitorReducer.filterAndSort(
            procs,
            MonitorUiOptions(sortField = MonitorSortField.NAME, sortOrder = MonitorSortOrder.ASC)
        )
        assertThat(byNameAsc.map { it.name }).containsExactly("alacritty", "zsh").inOrder()
    }

    @Test
    fun aggregateByParentApp_rollsChildUsageIntoParentWithoutCollapsingSystemd() {
        val systemd = sample(10, ppid = 1, name = "systemd", cpu = 0.1f, rssMb = 10)
        val parent = sample(100, ppid = 10, name = "firefox", cpu = 5f, rssMb = 300)
        val child = sample(101, ppid = 100, name = "Web Content", cpu = 15f, rssMb = 500)

        val grouped = MonitorReducer.aggregateByParentApp(listOf(systemd, parent, child))
        val fxGroup = grouped.first { it.pid == 100 }
        assertThat(fxGroup.cpuPercent).isWithin(0.01f).of(20f)
        assertThat(fxGroup.rssBytes).isEqualTo(800L * 1024L * 1024L)
        assertThat(fxGroup.childCount).isEqualTo(1)
        assertThat(grouped.any { it.pid == 10 }).isTrue()
    }

    @Test
    fun reconcilePausedList_marksVanishedProcessesDeadAndPreservesOrder() {
        val frozen = listOf(sample(10, cpu = 40f), sample(20, cpu = 20f))
        val latest = listOf(sample(20, cpu = 5f))

        val reconciled = MonitorReducer.reconcilePausedList(frozen, latest)
        assertThat(reconciled.map { it.pid }).containsExactly(10, 20).inOrder()
        assertThat(reconciled[0].state).isEqualTo("X")
        assertThat(reconciled[0].cpuPercent).isEqualTo(0f)
        assertThat(reconciled[1].cpuPercent).isWithin(0.01f).of(5f)
    }

    @Test
    fun reconcileLockedOrder_whenMetricsChange_preservesOrderAndKeepsExitedExpandedPid() {
        val locked = listOf(sample(10, cpu = 40f), sample(20, cpu = 20f), sample(30, cpu = 5f))
        val fresh = listOf(sample(30, cpu = 70f), sample(10, cpu = 2f))

        val reconciled = MonitorReducer.reconcileLockedOrder(locked, fresh, expandedPid = 20)
        assertThat(reconciled.map { it.pid }).containsExactly(10, 20, 30).inOrder()
        assertThat(reconciled[0].cpuPercent).isWithin(0.01f).of(2f)
        assertThat(reconciled[1].state).isEqualTo("X")
        assertThat(reconciled[2].cpuPercent).isWithin(0.01f).of(70f)
    }
}
