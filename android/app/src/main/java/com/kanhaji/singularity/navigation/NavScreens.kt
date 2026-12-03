package com.kanhaji.singularity.navigation

import androidx.compose.runtime.Composable
import com.kanhaji.core.navigation.screen.NavScreen
import com.kanhaji.feature.settings.presentation.screen.SettingsScreen
import com.kanhaji.singularity.feature.auth.AuthSettingsScreen
import com.kanhaji.singularity.feature.home.HomeScreenContent
import com.kanhaji.singularity.feature.power.PowerControlsScreen
import kotlinx.serialization.Serializable

@Serializable
object HomeScreen : NavScreen {
    @Composable
    override fun Content() {
        HomeScreenContent()
    }
}

@Serializable
object SettingsNavScreen : NavScreen {
    @Composable
    override fun Content() {
        SettingsScreen()
    }
}

@Serializable
object AuthSettingsNavScreen : NavScreen {
    @Composable
    override fun Content() {
        AuthSettingsScreen()
    }
}

@Serializable
object PowerControlsNavScreen : NavScreen {
    @Composable
    override fun Content() {
        PowerControlsScreen()
    }
}

@Serializable
object CameraControlNavScreen : NavScreen {
    @Composable
    override fun Content() {
        com.kanhaji.singularity.feature.camera.CameraControlScreen()
    }
}

@Serializable
object AudioControlNavScreen : NavScreen {
    @Composable
    override fun Content() {
        com.kanhaji.singularity.feature.audio.ui.AudioControlScreen()
    }
}

@Serializable
data class FileBrowserNavScreen(val path: String = "~") : NavScreen {
    @Composable
    override fun Content() {
        com.kanhaji.singularity.feature.files.FileBrowserScreen(path)
    }
}

@Serializable
object SystemMonitorNavScreen : NavScreen {
    @Composable
    override fun Content() {
        com.kanhaji.singularity.feature.monitor.ui.SystemMonitorScreen()
    }
}

@Serializable
object TerminalNavScreen : NavScreen {
    @Composable
    override fun Content() {
        com.kanhaji.singularity.feature.terminal.ui.TerminalScreen()
    }
}
