package com.kanhaji.singularity.feature.terminal.di

import com.kanhaji.singularity.feature.terminal.data.KSafeTerminalPreferences
import com.kanhaji.singularity.feature.terminal.data.TerminalDataSource
import com.kanhaji.singularity.feature.terminal.data.TerminalPreferencesStore
import com.kanhaji.singularity.feature.terminal.data.TerminalRepository
import com.kanhaji.singularity.feature.terminal.viewmodel.TerminalViewModel
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val terminalModule = module {
    single<TerminalDataSource> { TerminalRepository }
    single<TerminalPreferencesStore> { KSafeTerminalPreferences }
    viewModel { TerminalViewModel(dataSource = get(), preferences = get()) }
}
