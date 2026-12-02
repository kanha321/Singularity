package com.kanhaji.singularity.feature.monitor.di

import com.kanhaji.singularity.feature.monitor.data.MonitorDataSource
import com.kanhaji.singularity.feature.monitor.data.SystemMonitorRepository
import com.kanhaji.singularity.feature.monitor.viewmodel.SystemMonitorViewModel
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val monitorModule = module {
    single<MonitorDataSource> { SystemMonitorRepository }
    viewModel { SystemMonitorViewModel(dataSource = get()) }
}
