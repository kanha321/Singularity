package com.kanhaji.singularity.feature.home.model

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Fingerprint
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.MonitorHeart
import androidx.compose.material.icons.outlined.Terminal
import androidx.compose.material.icons.outlined.PowerSettingsNew
import androidx.compose.material.icons.outlined.Speaker
import androidx.compose.material.icons.outlined.Videocam

object HomeFeatureCatalog {
    fun featureCards(
        onOpenAuth: () -> Unit,
        onOpenPower: () -> Unit,
        onOpenFiles: () -> Unit,
        onOpenCamera: () -> Unit,
        onOpenAudio: () -> Unit = {},
        onOpenMonitor: () -> Unit = {},
        onOpenTerminal: () -> Unit = {},
        audioSubtitle: String = "Laptop & displays",
        isCameraActive: Boolean = false
    ) = listOf(
        FeatureCardModel(
            id = "audio_feature",
            title = "Audio Output",
            subtitle = audioSubtitle,
            icon = Icons.Outlined.Speaker,
            statusText = "Route",
            isHighlighted = true,
            onClick = onOpenAudio
        ),
        FeatureCardModel(
            id = "auth_feature",
            title = "Authentication",
            subtitle = "Biometric policies & PAM",
            icon = Icons.Default.Fingerprint,
            statusText = "Configure",
            isHighlighted = true,
            onClick = onOpenAuth
        ),
        FeatureCardModel(
            id = "power_feature",
            title = "Power Controls",
            subtitle = "Sleep, reboot & shutdown",
            icon = Icons.Outlined.PowerSettingsNew,
            statusText = "Control",
            isHighlighted = true,
            onClick = onOpenPower
        ),
        FeatureCardModel(
            id = "camera_feature",
            title = "Continuity Camera",
            subtitle = if (isCameraActive) "Live streaming to PC" else "Webcam & mic streaming",
            icon = Icons.Outlined.Videocam,
            statusText = if (isCameraActive) "Live" else "Camera",
            isHighlighted = true,
            isAlert = isCameraActive,
            onClick = onOpenCamera
        ),
        FeatureCardModel(
            id = "files_feature",
            title = "Remote Files",
            subtitle = "Browse & stream laptop files",
            icon = Icons.Outlined.Folder,
            statusText = "Browse",
            isHighlighted = true,
            onClick = onOpenFiles
        ),
        FeatureCardModel(
            id = "system_monitor_feature",
            title = "System Monitor",
            subtitle = "Live CPU, RAM & processes",
            icon = Icons.Outlined.MonitorHeart,
            statusText = "Monitor",
            isHighlighted = true,
            onClick = onOpenMonitor
        ),
        FeatureCardModel(
            id = "pc_terminal_feature",
            title = "PC Terminal",
            subtitle = "Remote shell, Kitty images & spring cursor",
            icon = Icons.Outlined.Terminal,
            statusText = "Launch",
            isHighlighted = true,
            onClick = onOpenTerminal
        )
    )
}
