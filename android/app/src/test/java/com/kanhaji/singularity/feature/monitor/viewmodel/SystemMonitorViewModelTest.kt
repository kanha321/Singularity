package com.kanhaji.singularity.feature.monitor.viewmodel

import app.cash.turbine.test
import com.google.common.truth.Truth.assertThat
import com.kanhaji.singularity.feature.monitor.data.MonitorDataSource
import com.kanhaji.singularity.feature.monitor.data.MonitorStreamEvent
import com.kanhaji.singularity.feature.monitor.di.monitorModule
import com.kanhaji.singularity.feature.monitor.model.ProcessDetail
import com.kanhaji.singularity.feature.monitor.model.ProcessSample
import com.kanhaji.singularity.feature.monitor.model.ProcessSignal
import com.kanhaji.singularity.feature.monitor.model.SystemMonitorSnapshot
import com.kanhaji.singularity.testutil.MainDispatcherRule
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Rule
import org.junit.Test
import org.koin.core.annotation.KoinExperimentalAPI
import org.koin.test.verify.verify

@OptIn(ExperimentalCoroutinesApi::class)
class SystemMonitorViewModelTest {

    @get:Rule
    val mainDispatcherRule = MainDispatcherRule()

    private class FakeMonitorDataSource : MonitorDataSource {
        val stream = MutableSharedFlow<MonitorStreamEvent>(replay = 1)
        var detailCalls = 0
        var lastSignal: Pair<Int, ProcessSignal>? = null

        override fun streamMonitor(intervalMs: Long, baseUrlOverride: String?): Flow<MonitorStreamEvent> = stream

        override suspend fun fetchProcessDetail(pid: Int, baseUrlOverride: String?): Result<ProcessDetail> {
            detailCalls++
            return Result.success(
                ProcessDetail(
                    pid = pid,
                    parentName = "systemd",
                    statusLabel = "Sleeping",
                    ioReadBytes = 1024L,
                    ioWriteBytes = 512L,
                    pssBytes = 4096L,
                    swapBytes = 0L
                )
            )
        }

        override suspend fun sendProcessSignal(
            pid: Int,
            signal: ProcessSignal,
            baseUrlOverride: String?
        ): Result<Unit> {
            lastSignal = pid to signal
            return Result.success(Unit)
        }
    }

    private fun sampleSnapshot(ts: Long, procs: List<ProcessSample>) = SystemMonitorSnapshot(
        timestampMs = ts,
        hostname = "arch",
        uptimeSecs = ts / 1000L,
        totalCpuPercent = procs.sumOf { it.cpuPercent.toDouble() }.toFloat(),
        coreCount = 4,
        cores = emptyList(),
        usedRamBytes = 2048L,
        totalRamBytes = 8192L,
        availableRamBytes = 6144L,
        usedSwapBytes = 0L,
        totalSwapBytes = 0L,
        processCount = procs.size,
        processes = procs
    )

    private fun proc(pid: Int, name: String, cpu: Float) = ProcessSample(
        pid = pid,
        ppid = 1,
        name = name,
        cmdline = name,
        user = "kanhaji",
        state = "S",
        cpuPercent = cpu,
        rssBytes = 1024L * pid,
        ramPercent = 1.0f,
        threads = 1,
        nice = 0,
        isKernelThread = false,
        uptimeSecs = 100L
    )

    @Test
    fun uiState_whenScrollingActive_defersTickUntilScrollEndsAndFlushesLatest() = runTest {
        val fake = FakeMonitorDataSource()
        val dispatcher = mainDispatcherRule.testDispatcher
        val vm = SystemMonitorViewModel(
            dataSource = fake,
            ioDispatcher = dispatcher,
            defaultDispatcher = dispatcher,
            searchDebounceMs = 0L
        )

        vm.uiState.test {
            val initial = awaitItem()
            assertThat(initial.snapshot).isNull()

            fake.stream.emit(MonitorStreamEvent.Data(sampleSnapshot(1000L, listOf(proc(10, "firefox", 12f)))))
            runCurrent()
            val first = awaitItem()
            assertThat(first.processes.map { it.name }).containsExactly("firefox")

            vm.setScrollInProgress(true)
            runCurrent()

            fake.stream.emit(MonitorStreamEvent.Data(sampleSnapshot(2000L, listOf(proc(20, "cargo", 40f)))))
            runCurrent()
            expectNoEvents()

            vm.setScrollInProgress(false)
            runCurrent()
            val flushed = awaitItem()
            assertThat(flushed.processes.map { it.name }).containsExactly("cargo")
            cancelAndIgnoreRemainingEvents()
        }
    }

    @Test
    fun toggleExpandPid_whenExpanded_fetchesDetailAndHistoryThenStopsOnCollapse() = runTest {
        val fake = FakeMonitorDataSource()
        val dispatcher = mainDispatcherRule.testDispatcher
        val vm = SystemMonitorViewModel(
            dataSource = fake,
            ioDispatcher = dispatcher,
            defaultDispatcher = dispatcher,
            searchDebounceMs = 0L
        )

        vm.uiState.test {
            awaitItem()
            fake.stream.emit(MonitorStreamEvent.Data(sampleSnapshot(1000L, listOf(proc(42, "nvim", 15f)))))
            runCurrent()
            awaitItem()

            vm.toggleExpandPid(42)
            runCurrent()
            val expanded = expectMostRecentItem()
            assertThat(expanded.expandedPid).isEqualTo(42)
            assertThat(expanded.expandedDetail?.parentName).isEqualTo("systemd")
            assertThat(expanded.expandedCpuHistory.values).containsExactly(15f)
            val callsAfterExpand = fake.detailCalls

            vm.toggleExpandPid(42)
            runCurrent()
            advanceTimeBy(2500L)
            runCurrent()
            val collapsed = expectMostRecentItem()
            assertThat(collapsed.expandedPid).isNull()
            assertThat(collapsed.expandedDetail).isNull()
            assertThat(collapsed.expandedCpuHistory.values).isEmpty()
            assertThat(fake.detailCalls).isEqualTo(callsAfterExpand)

            cancelAndIgnoreRemainingEvents()
        }
    }

    @Test
    fun uiState_whenCardExpanded_locksOrderDuringMetricChangesUntilCollapsed() = runTest {
        val fake = FakeMonitorDataSource()
        val dispatcher = mainDispatcherRule.testDispatcher
        val vm = SystemMonitorViewModel(
            dataSource = fake,
            ioDispatcher = dispatcher,
            defaultDispatcher = dispatcher,
            searchDebounceMs = 0L
        )

        vm.uiState.test {
            awaitItem()
            fake.stream.emit(MonitorStreamEvent.Data(sampleSnapshot(1000L, listOf(proc(10, "firefox", 40f), proc(20, "cargo", 15f)))))
            runCurrent()
            val initial = awaitItem()
            assertThat(initial.processes.map { it.pid }).containsExactly(10, 20).inOrder()
            assertThat(initial.isOrderLocked).isFalse()

            vm.toggleExpandPid(20)
            runCurrent()
            val expanded = expectMostRecentItem()
            assertThat(expanded.isOrderLocked).isTrue()
            assertThat(expanded.processes.map { it.pid }).containsExactly(10, 20).inOrder()

            fake.stream.emit(MonitorStreamEvent.Data(sampleSnapshot(2000L, listOf(proc(20, "cargo", 90f), proc(10, "firefox", 2f)))))
            runCurrent()
            val updatedWhileLocked = expectMostRecentItem()
            assertThat(updatedWhileLocked.isOrderLocked).isTrue()
            assertThat(updatedWhileLocked.processes.map { it.pid }).containsExactly(10, 20).inOrder()
            assertThat(updatedWhileLocked.processes[0].cpuPercent).isWithin(0.01f).of(2f)
            assertThat(updatedWhileLocked.processes[1].cpuPercent).isWithin(0.01f).of(90f)

            vm.toggleExpandPid(20)
            runCurrent()
            val unlocked = expectMostRecentItem()
            assertThat(unlocked.isOrderLocked).isFalse()
            assertThat(unlocked.processes.map { it.pid }).containsExactly(20, 10).inOrder()

            cancelAndIgnoreRemainingEvents()
        }
    }

    @OptIn(KoinExperimentalAPI::class)
    @Test
    fun monitorModule_koinGraph_resolvesCleanly() {
        monitorModule.verify()
    }
}
