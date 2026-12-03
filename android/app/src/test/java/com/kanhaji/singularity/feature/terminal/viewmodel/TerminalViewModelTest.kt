package com.kanhaji.singularity.feature.terminal.viewmodel

import app.cash.turbine.test
import com.google.common.truth.Truth.assertThat
import com.kanhaji.singularity.feature.terminal.data.InMemoryTerminalPreferences
import com.kanhaji.singularity.feature.terminal.data.TerminalDataSource
import com.kanhaji.singularity.feature.terminal.di.terminalModule
import com.kanhaji.singularity.feature.terminal.model.TerminalConnectionState
import com.kanhaji.singularity.feature.terminal.model.TerminalCursorShape
import com.kanhaji.singularity.feature.terminal.model.TerminalScreenCallbacks
import com.kanhaji.singularity.feature.terminal.model.TerminalSessionHandle
import com.kanhaji.singularity.feature.terminal.model.TerminalSessionInfo
import com.kanhaji.singularity.feature.terminal.ui.view.ModifierKeyState
import com.kanhaji.singularity.feature.terminal.ui.view.TerminalExtraKey
import com.kanhaji.singularity.testutil.MainDispatcherRule
import com.termux.terminal.TerminalSession
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Rule
import org.junit.Test
import org.koin.core.annotation.KoinExperimentalAPI
import org.koin.test.verify.verify

@OptIn(ExperimentalCoroutinesApi::class)
class TerminalViewModelTest {

    @get:Rule
    val mainDispatcherRule = MainDispatcherRule()

    private class FakeSessionHandle(info: TerminalSessionInfo) : TerminalSessionHandle {
        override val sessionId: String = info.id
        private val _title = MutableStateFlow(info.title)
        override val title: StateFlow<String> = _title.asStateFlow()
        private val _isRunning = MutableStateFlow(!info.exited)
        override val isRunning: StateFlow<Boolean> = _isRunning.asStateFlow()
        private val _exitCode = MutableStateFlow(info.exitCode)
        override val exitCode: StateFlow<Int?> = _exitCode.asStateFlow()

        val writtenBytes = mutableListOf<ByteArray>()
        val signals = mutableListOf<Int>()
        var detached = false

        override fun attachScreenCallbacks(callbacks: TerminalScreenCallbacks?) = Unit
        override fun writeBytes(bytes: ByteArray) { writtenBytes.add(bytes) }
        override fun writeText(text: String) { writtenBytes.add(text.toByteArray()) }
        override fun sendSignal(sig: Int) { signals.add(sig) }
        override fun resize(cols: Int, rows: Int, xpix: Int, ypix: Int) = Unit
        override fun pasteText(text: String) { writeText(text) }
        override fun androidTerminalSession(): TerminalSession? = null
        override fun detach() { detached = true }

        fun simulateRemoteExit(code: Int) {
            _exitCode.value = code
            _isRunning.value = false
        }
    }

    private class FakeTerminalDataSource : TerminalDataSource {
        var listResult: Result<List<TerminalSessionInfo>> = Result.success(emptyList())
        var nextIdCounter = 1
        val handlesCreated = linkedMapOf<String, FakeSessionHandle>()
        val closedIds = mutableListOf<String>()

        override suspend fun listSessions(baseUrlOverride: String?): Result<List<TerminalSessionInfo>> = listResult

        override suspend fun createSession(
            title: String?,
            cols: Int,
            rows: Int,
            baseUrlOverride: String?
        ): Result<TerminalSessionInfo> {
            val id = "sess-${nextIdCounter++}"
            return Result.success(
                TerminalSessionInfo(
                    id = id,
                    title = title ?: "Shell",
                    shell = "/bin/zsh",
                    cols = cols,
                    rows = rows,
                    clients = 1,
                    exited = false,
                    exitCode = null
                )
            )
        }

        override suspend fun closeSession(sessionId: String, baseUrlOverride: String?): Result<Unit> {
            closedIds.add(sessionId)
            return Result.success(Unit)
        }

        override fun openSessionHandle(sessionInfo: TerminalSessionInfo, baseUrlOverride: String?): TerminalSessionHandle {
            return handlesCreated.getOrPut(sessionInfo.id) { FakeSessionHandle(sessionInfo) }
        }
    }

    @Test
    fun init_whenNoRemoteSessions_createsAndAttachesInitialTab() = runTest {
        val fake = FakeTerminalDataSource()
        val vm = TerminalViewModel(fake)
        runCurrent()

        val state = vm.uiState.value
        assertThat(state.connectionState).isEqualTo(TerminalConnectionState.Connected)
        assertThat(state.tabs).hasSize(1)
        assertThat(state.activeTabId).isEqualTo("sess-1")
        assertThat(vm.activeHandle.value?.sessionId).isEqualTo("sess-1")
    }

    @Test
    fun init_whenExistingSessionsPresent_restoresAllTabs() = runTest {
        val fake = FakeTerminalDataSource().apply {
            listResult = Result.success(
                listOf(
                    TerminalSessionInfo("existing-a", "nvim", "/bin/zsh", 80, 24, 0, false, null),
                    TerminalSessionInfo("existing-b", "btop", "/bin/zsh", 80, 24, 0, false, null)
                )
            )
        }
        val vm = TerminalViewModel(fake)
        runCurrent()

        val state = vm.uiState.value
        assertThat(state.tabs.map { it.id }).containsExactly("existing-a", "existing-b").inOrder()
        assertThat(state.activeTabId).isEqualTo("existing-a")
    }

    @Test
    fun init_whenDaemonUnreachable_setsErrorAndRecoversOnRetry() = runTest {
        val fake = FakeTerminalDataSource().apply {
            listResult = Result.failure(IllegalStateException("Connection refused"))
        }
        val vm = TerminalViewModel(fake)
        runCurrent()

        assertThat(vm.uiState.value.connectionState).isInstanceOf(TerminalConnectionState.Error::class.java)

        fake.listResult = Result.success(emptyList())
        vm.connectAndSyncSessions()
        runCurrent()

        assertThat(vm.uiState.value.connectionState).isEqualTo(TerminalConnectionState.Connected)
        assertThat(vm.uiState.value.tabs).hasSize(1)
    }

    @Test
    fun createAndCloseTabs_switchesActiveTabAndDetachesClosedHandle() = runTest {
        val fake = FakeTerminalDataSource()
        val vm = TerminalViewModel(fake)
        runCurrent()

        vm.createNewTab()
        runCurrent()

        assertThat(vm.uiState.value.tabs).hasSize(2)
        assertThat(vm.uiState.value.activeTabId).isEqualTo("sess-2")

        vm.closeTab("sess-2")
        runCurrent()

        assertThat(fake.handlesCreated["sess-2"]?.detached).isTrue()
        assertThat(fake.closedIds).contains("sess-2")
        assertThat(vm.uiState.value.tabs).hasSize(1)
        assertThat(vm.uiState.value.activeTabId).isEqualTo("sess-1")
    }

    @Test
    fun onExtraKeyPressed_cyclesCtrlAndConsumesLatchOnNextKey() = runTest {
        val fake = FakeTerminalDataSource()
        val vm = TerminalViewModel(fake)
        runCurrent()

        vm.onExtraKeyPressed(TerminalExtraKey.CTRL)
        assertThat(vm.uiState.value.ctrlState).isEqualTo(ModifierKeyState.LATCHED)

        vm.onExtraKeyPressed(TerminalExtraKey.ESC)
        assertThat(vm.uiState.value.ctrlState).isEqualTo(ModifierKeyState.OFF)
        assertThat(fake.handlesCreated["sess-1"]?.writtenBytes?.last()).isEqualTo(byteArrayOf(0x1B))
    }

    @Test
    fun updateCursorConfig_emitsUpdatedNeovideSettings() = runTest {
        val fake = FakeTerminalDataSource()
        val vm = TerminalViewModel(fake)
        runCurrent()

        vm.uiState.test {
            val initial = awaitItem()
            assertThat(initial.cursorConfig.followTuiShape).isTrue()

            vm.setCursorShape(TerminalCursorShape.BAR)
            val updated = awaitItem()
            assertThat(updated.cursorConfig.shape).isEqualTo(TerminalCursorShape.BAR)
            assertThat(updated.cursorConfig.followTuiShape).isFalse()

            vm.updateFontSize(1.5f)
            assertThat(awaitItem().fontSizeSp).isEqualTo(3f)

            vm.updateFontSize(40f)
            assertThat(awaitItem().fontSizeSp).isEqualTo(32f)
        }
    }

    @Test
    fun updateFontSize_defaultsTo8sp_andRemembersAcrossRecreate() = runTest {
        val prefs = InMemoryTerminalPreferences()
        val vm1 = TerminalViewModel(FakeTerminalDataSource(), prefs)
        runCurrent()

        assertThat(vm1.uiState.value.fontSizeSp).isEqualTo(8.0f)

        vm1.updateFontSize(11.5f)
        assertThat(vm1.uiState.value.fontSizeSp).isEqualTo(11.5f)

        val vm2 = TerminalViewModel(FakeTerminalDataSource(), prefs)
        runCurrent()
        assertThat(vm2.uiState.value.fontSizeSp).isEqualTo(11.5f)
    }

    @Test
    fun remoteExit_whenLastTab_closesDaemonSessionAndEmitsCloseScreen() = runTest {
        val fake = FakeTerminalDataSource()
        val vm = TerminalViewModel(fake)
        runCurrent()

        vm.navEffects.test {
            fake.handlesCreated.getValue("sess-1").simulateRemoteExit(0)
            runCurrent()

            assertThat(awaitItem()).isEqualTo(TerminalNavEffect.CloseScreen)
            assertThat(fake.handlesCreated.getValue("sess-1").detached).isTrue()
            assertThat(fake.closedIds).contains("sess-1")
            assertThat(vm.uiState.value.tabs).isEmpty()
            expectNoEvents()
        }
    }

    @Test
    fun remoteExit_whenMultipleTabs_closesExitedTabWithoutClosingScreen() = runTest {
        val fake = FakeTerminalDataSource()
        val vm = TerminalViewModel(fake)
        runCurrent()

        vm.createNewTab()
        runCurrent()
        assertThat(vm.uiState.value.tabs).hasSize(2)
        assertThat(vm.uiState.value.activeTabId).isEqualTo("sess-2")

        vm.navEffects.test {
            fake.handlesCreated.getValue("sess-1").simulateRemoteExit(0)
            runCurrent()

            expectNoEvents()
            assertThat(fake.handlesCreated.getValue("sess-1").detached).isTrue()
            assertThat(fake.closedIds).contains("sess-1")
            assertThat(vm.uiState.value.tabs.map { it.id }).containsExactly("sess-2")
            assertThat(vm.uiState.value.activeTabId).isEqualTo("sess-2")
        }
    }

    @Test
    fun closeTab_onLastManualTab_emitsCloseScreen() = runTest {
        val fake = FakeTerminalDataSource()
        val vm = TerminalViewModel(fake)
        runCurrent()

        vm.navEffects.test {
            vm.closeTab("sess-1")
            runCurrent()

            assertThat(awaitItem()).isEqualTo(TerminalNavEffect.CloseScreen)
            assertThat(fake.handlesCreated.getValue("sess-1").detached).isTrue()
            assertThat(fake.closedIds).contains("sess-1")
            assertThat(vm.uiState.value.tabs).isEmpty()
            expectNoEvents()
        }
    }

    @OptIn(KoinExperimentalAPI::class)
    @Test
    fun terminalModule_koinGraph_resolvesCleanly() {
        terminalModule.verify()
    }
}
