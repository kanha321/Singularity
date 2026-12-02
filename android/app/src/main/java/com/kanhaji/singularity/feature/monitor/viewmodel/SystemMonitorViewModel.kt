package com.kanhaji.singularity.feature.monitor.viewmodel

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.kanhaji.singularity.feature.monitor.data.MonitorDataSource
import com.kanhaji.singularity.feature.monitor.data.MonitorReducer
import com.kanhaji.singularity.feature.monitor.data.MonitorStreamEvent
import com.kanhaji.singularity.feature.monitor.data.SystemMonitorRepository
import com.kanhaji.singularity.feature.monitor.model.*
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.*
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

@OptIn(FlowPreview::class, ExperimentalCoroutinesApi::class)
class SystemMonitorViewModel(
    private val dataSource: MonitorDataSource = SystemMonitorRepository,
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
    private val defaultDispatcher: CoroutineDispatcher = Dispatchers.Default,
    private val searchDebounceMs: Long = 60L
) : ViewModel() {

    private data class StreamAccumulator(
        val latest: SystemMonitorSnapshot? = null,
        val cpuHistory: FloatSeries = FloatSeries.Empty,
        val ramHistory: FloatSeries = FloatSeries.Empty,
        val streamError: String? = null
    )

    private data class OrderLockKey(
        val sortField: MonitorSortField,
        val sortOrder: MonitorSortOrder,
        val searchQuery: String,
        val showKernelThreads: Boolean,
        val groupByApp: Boolean
    )

    private fun MonitorUiOptions.toLockKey() = OrderLockKey(
        sortField = sortField,
        sortOrder = sortOrder,
        searchQuery = searchQuery,
        showKernelThreads = showKernelThreads,
        groupByApp = groupByApp
    )

    private data class OrderLockCache(
        val key: OrderLockKey,
        val items: List<ProcessSample>
    )

    private val historyLock = Any()
    private val pidRings = HashMap<Int, ArrayDeque<Float>>(512)
    private val orderLockMonitor = Any()
    @Volatile
    private var orderLockCache: OrderLockCache? = null

    private val _searchQuery = MutableStateFlow("")
    val searchQuery: StateFlow<String> = _searchQuery.asStateFlow()

    private val _options = MutableStateFlow(MonitorUiOptions())
    private val _frozenSnapshot = MutableStateFlow<SystemMonitorSnapshot?>(null)
    private val _expandedPid = MutableStateFlow<Int?>(null)
    private val _isScrolling = MutableStateFlow(false)

    private val _snackbarMessages = MutableSharedFlow<String>(extraBufferCapacity = 8)
    val snackbarMessages: SharedFlow<String> = _snackbarMessages.asSharedFlow()

    private val streamAccumulator: Flow<StreamAccumulator> = dataSource.streamMonitor(1000L)
        .scan(StreamAccumulator()) { acc, event ->
            when (event) {
                MonitorStreamEvent.Connecting -> acc.copy(streamError = null)
                is MonitorStreamEvent.Error -> acc.copy(streamError = event.message)
                is MonitorStreamEvent.Data -> {
                    val snap = event.snapshot
                    updatePidRings(snap.processes)
                    acc.copy(
                        latest = snap,
                        cpuHistory = FloatSeries(MonitorReducer.appendHistory(acc.cpuHistory.values, snap.totalCpuPercent, 60)),
                        ramHistory = FloatSeries(MonitorReducer.appendHistory(acc.ramHistory.values, snap.ramUsageFraction * 100f, 60)),
                        streamError = null
                    )
                }
            }
        }
        .flowOn(defaultDispatcher)
        .shareIn(viewModelScope, SharingStarted.WhileSubscribed(1_500L), replay = 1)

    private val settledAccumulator: Flow<StreamAccumulator> = combine(
        streamAccumulator,
        _isScrolling
    ) { acc, scrolling -> acc to scrolling }
        .filter { (acc, scrolling) -> !scrolling || acc.latest == null }
        .map { (acc, _) -> acc }
        .conflate()

    private val expandedDetailFlow: Flow<ProcessDetail?> = _expandedPid
        .flatMapLatest { pid ->
            if (pid == null) {
                flowOf(null)
            } else {
                flow {
                    emit(null)
                    while (currentCoroutineContext().isActive) {
                        dataSource.fetchProcessDetail(pid).onSuccess { emit(it) }
                        delay(1000L)
                    }
                }.flowOn(ioDispatcher)
            }
        }

    private data class ControlState(
        val options: MonitorUiOptions,
        val debouncedQuery: String,
        val frozen: SystemMonitorSnapshot?,
        val expandedPid: Int?,
        val expandedDetail: ProcessDetail?
    )

    private val controlStateFlow: Flow<ControlState> = combine(
        _options,
        _searchQuery
            .debounce { query -> if (query.isEmpty()) 0L else searchDebounceMs }
            .distinctUntilChanged(),
        _frozenSnapshot,
        _expandedPid,
        expandedDetailFlow
    ) { options, query, frozen, expPid, expDetail ->
        ControlState(options, query, frozen, expPid, expDetail)
    }

    val uiState: StateFlow<MonitorUiState> = combine(
        settledAccumulator,
        controlStateFlow
    ) { acc, ctrl ->
        acc to ctrl
    }.mapLatest { (acc, ctrl) ->
        val effectiveOptions = ctrl.options.copy(searchQuery = ctrl.debouncedQuery)
        val active = if (effectiveOptions.isPaused) ctrl.frozen ?: acc.latest else acc.latest
        val lockKey = effectiveOptions.toLockKey()
        val isOrderLocked = !effectiveOptions.isPaused && ctrl.expandedPid != null

        val filtered = when {
            active == null -> emptyList()
            effectiveOptions.isPaused && ctrl.frozen != null && acc.latest != null -> {
                val baseFiltered = MonitorReducer.applyFilters(ctrl.frozen.processes, effectiveOptions)
                val freshFiltered = MonitorReducer.applyFilters(acc.latest.processes, effectiveOptions)
                MonitorReducer.reconcilePausedList(baseFiltered, freshFiltered)
            }
            isOrderLocked -> {
                val freshFiltered = MonitorReducer.applyFilters(active.processes, effectiveOptions)
                synchronized(orderLockMonitor) {
                    val cache = orderLockCache
                    if (cache != null && cache.key == lockKey) {
                        val reconciled = MonitorReducer.reconcileLockedOrder(cache.items, freshFiltered, ctrl.expandedPid)
                        orderLockCache = OrderLockCache(lockKey, reconciled)
                        reconciled
                    } else {
                        val freshSorted = MonitorReducer.sortProcesses(freshFiltered, effectiveOptions)
                        orderLockCache = OrderLockCache(lockKey, freshSorted)
                        freshSorted
                    }
                }
            }
            else -> {
                synchronized(orderLockMonitor) { orderLockCache = null }
                MonitorReducer.filterAndSort(active.processes, effectiveOptions)
            }
        }
        MonitorUiState(
            snapshot = active,
            processes = filtered,
            cpuHistory = acc.cpuHistory,
            ramHistory = acc.ramHistory,
            options = effectiveOptions,
            expandedPid = ctrl.expandedPid,
            expandedDetail = ctrl.expandedDetail,
            expandedCpuHistory = readPidHistory(ctrl.expandedPid),
            isOrderLocked = isOrderLocked,
            streamError = acc.streamError
        )
    }
        .flowOn(defaultDispatcher)
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(1_500L), MonitorUiState())

    private fun updatePidRings(processes: List<ProcessSample>) {
        synchronized(historyLock) {
            val active = HashSet<Int>(processes.size)
            for (proc in processes) {
                active.add(proc.pid)
                val ring = pidRings.getOrPut(proc.pid) { ArrayDeque(30) }
                if (ring.size >= 30) ring.removeFirst()
                ring.addLast(proc.cpuPercent)
            }
            val iter = pidRings.keys.iterator()
            while (iter.hasNext()) {
                if (!active.contains(iter.next())) iter.remove()
            }
        }
    }

    private fun readPidHistory(pid: Int?): FloatSeries {
        if (pid == null) return FloatSeries.Empty
        synchronized(historyLock) {
            val ring = pidRings[pid] ?: return FloatSeries.Empty
            return if (ring.isEmpty()) FloatSeries.Empty else FloatSeries(ring.toList())
        }
    }

    fun setSearchQuery(query: String) {
        _searchQuery.value = query
    }

    fun selectSort(field: MonitorSortField) {
        _options.update { curr ->
            val nextOrder = if (curr.sortField == field) {
                if (curr.sortOrder == MonitorSortOrder.DESC) MonitorSortOrder.ASC else MonitorSortOrder.DESC
            } else {
                if (field == MonitorSortField.NAME || field == MonitorSortField.PID) MonitorSortOrder.ASC else MonitorSortOrder.DESC
            }
            curr.copy(sortField = field, sortOrder = nextOrder)
        }
    }

    fun toggleGroupApps() {
        _options.update { it.copy(groupByApp = !it.groupByApp) }
    }

    fun togglePerCoreScale(enabled: Boolean) {
        _options.update { it.copy(perCoreScale = enabled) }
    }

    fun toggleKernelThreads(enabled: Boolean) {
        _options.update { it.copy(showKernelThreads = enabled) }
    }

    fun togglePause() {
        val nextPaused = !_options.value.isPaused
        _frozenSnapshot.value = if (nextPaused) uiState.value.snapshot else null
        _options.update { it.copy(isPaused = nextPaused) }
    }

    fun toggleExpandPid(pid: Int) {
        _expandedPid.update { current ->
            val next = if (current == pid) null else pid
            synchronized(orderLockMonitor) {
                if (next == null) {
                    orderLockCache = null
                } else if (orderLockCache == null) {
                    val currentState = uiState.value
                    orderLockCache = OrderLockCache(currentState.options.toLockKey(), currentState.processes)
                }
            }
            next
        }
    }

    fun setScrollInProgress(scrolling: Boolean) {
        _isScrolling.value = scrolling
    }

    fun sendProcessSignal(process: ProcessSample, signal: ProcessSignal) {
        viewModelScope.launch(ioDispatcher) {
            dataSource.sendProcessSignal(process.pid, signal)
                .onSuccess { _snackbarMessages.tryEmit("Sent ${signal.label} to ${process.name}") }
                .onFailure { _snackbarMessages.tryEmit(it.message ?: "Signal failed") }
        }
    }
}
