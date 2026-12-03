package com.kanhaji.singularity.service.bridge

import java.net.URI

/**
 * Resolves workstation file-server URLs with ADB loopback (`127.0.0.1`) prioritized ahead of
 * LAN IPs so active USB/ADB reverse tunnels connect immediately (~5 ms) without stalling on
 * firewalled LAN TCP SYNs, while failed loopback (`ECONNREFUSED`) falls through in sub-millisecond time.
 */
object FileServerEndpointResolver {
    const val DEFAULT_PORT = 8920
    const val LOOPBACK_CONNECT_TIMEOUT_MS = 600
    const val LAN_CONNECT_TIMEOUT_MS = 1200

    fun candidateUrls(
        baseUrlOverride: String? = null,
        dynamicUrl: String? = AppBridgeState.fileServerUrl.value,
        lanUrl: String? = AppBridgeState.lanFileServerUrl.value
    ): List<String> {
        if (!baseUrlOverride.isNullOrBlank()) return listOf(baseUrlOverride)
        val port = extractPort(dynamicUrl) ?: extractPort(lanUrl) ?: DEFAULT_PORT
        return buildList {
            add("http://127.0.0.1:$port")
            if (port != DEFAULT_PORT) add("http://127.0.0.1:$DEFAULT_PORT")
            dynamicUrl
                ?.trim()
                ?.takeIf { it.isNotEmpty() && !isLoopback(it) && it !in this }
                ?.let(::add)
            lanUrl
                ?.trim()
                ?.takeIf { it.isNotEmpty() && !isLoopback(it) && it !in this }
                ?.let(::add)
        }.distinct()
    }

    fun connectTimeoutMs(baseUrl: String): Int =
        if (isLoopback(baseUrl)) LOOPBACK_CONNECT_TIMEOUT_MS else LAN_CONNECT_TIMEOUT_MS

    fun isLoopback(url: String): Boolean {
        val lower = url.trim().lowercase()
        return lower.startsWith("http://127.0.0.1") || lower.startsWith("http://localhost")
    }

    fun recordReachable(baseUrl: String, isOverride: Boolean = false) {
        if (!isOverride && baseUrl.isNotBlank()) {
            AppBridgeState.fileServerUrl.value = baseUrl
        }
    }

    private fun extractPort(url: String?): Int? =
        if (url.isNullOrBlank()) null
        else runCatching { URI(url).port.takeIf { it > 0 } }.getOrNull()
}
