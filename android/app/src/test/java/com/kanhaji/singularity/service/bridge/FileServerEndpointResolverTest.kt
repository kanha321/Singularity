package com.kanhaji.singularity.service.bridge

import com.google.common.truth.Truth.assertThat
import org.junit.Test

class FileServerEndpointResolverTest {

    @Test
    fun candidateUrls_prioritizesLoopbackBeforeLanUrl() {
        val candidates = FileServerEndpointResolver.candidateUrls(
            baseUrlOverride = null,
            dynamicUrl = "http://10.235.152.86:8920",
            lanUrl = "http://10.235.152.86:8920"
        )

        assertThat(candidates).containsExactly(
            "http://127.0.0.1:8920",
            "http://10.235.152.86:8920"
        ).inOrder()
    }

    @Test
    fun candidateUrls_whenOverrideProvided_returnsOnlyOverride() {
        val candidates = FileServerEndpointResolver.candidateUrls(
            baseUrlOverride = "http://127.0.0.1:45678",
            dynamicUrl = "http://10.235.152.86:8920",
            lanUrl = "http://10.235.152.86:8920"
        )

        assertThat(candidates).containsExactly("http://127.0.0.1:45678")
    }

    @Test
    fun candidateUrls_whenDynamicUsesCustomPort_includesLoopbackOnThatPort() {
        val candidates = FileServerEndpointResolver.candidateUrls(
            baseUrlOverride = null,
            dynamicUrl = "http://192.168.1.50:9920",
            lanUrl = null
        )

        assertThat(candidates).containsExactly(
            "http://127.0.0.1:9920",
            "http://127.0.0.1:8920",
            "http://192.168.1.50:9920"
        ).inOrder()
    }

    @Test
    fun connectTimeoutMs_usesFastLoopbackTimeoutAndBoundedLanTimeout() {
        assertThat(FileServerEndpointResolver.connectTimeoutMs("http://127.0.0.1:8920"))
            .isEqualTo(FileServerEndpointResolver.LOOPBACK_CONNECT_TIMEOUT_MS)
        assertThat(FileServerEndpointResolver.connectTimeoutMs("http://10.235.152.86:8920"))
            .isEqualTo(FileServerEndpointResolver.LAN_CONNECT_TIMEOUT_MS)
    }
}
