package com.kanhaji.singularity.security

import android.security.keystore.KeyPermanentlyInvalidatedException
import com.google.common.truth.Truth.assertThat
import org.junit.Test
import java.security.InvalidKeyException
import java.security.UnrecoverableKeyException

class KeystoreManagerPolicyTest {

    @Test
    fun isRecoverableKeystoreError_permanentlyInvalidated_returnsTrue() {
        assertThat(KeystoreManager.isRecoverableKeystoreError(KeyPermanentlyInvalidatedException())).isTrue()
    }

    @Test
    fun isRecoverableKeystoreError_unrecoverableAndInvalidKey_returnsTrue() {
        assertThat(KeystoreManager.isRecoverableKeystoreError(UnrecoverableKeyException("stale"))).isTrue()
        assertThat(KeystoreManager.isRecoverableKeystoreError(InvalidKeyException("bad"))).isTrue()
    }

    @Test
    fun isRecoverableKeystoreError_unrelatedException_returnsFalse() {
        assertThat(KeystoreManager.isRecoverableKeystoreError(IllegalStateException("other"))).isFalse()
    }

    @Test
    fun recoverInvalidatedKey_invalidatedOnFirstAttempt_regeneratesAndSucceeds() {
        val calls = mutableListOf<Boolean>()
        val warnings = mutableListOf<String>()
        val result = KeystoreManager.recoverInvalidatedKey(onWarn = warnings::add) { regenerate ->
            calls.add(regenerate)
            if (!regenerate) throw InvalidKeyException("invalidated")
            "fresh-crypto"
        }
        assertThat(result).isEqualTo("fresh-crypto")
        assertThat(calls).containsExactly(false, true).inOrder()
        assertThat(warnings).hasSize(1)
    }

    @Test
    fun recoverInvalidatedKey_nonRecoverableException_returnsNullWithoutRegenerating() {
        val calls = mutableListOf<Boolean>()
        val result: String? = KeystoreManager.recoverInvalidatedKey(onWarn = {}) { regenerate ->
            calls.add(regenerate)
            throw IllegalStateException("fatal")
        }
        assertThat(result).isNull()
        assertThat(calls).containsExactly(false)
    }

    @Test
    fun recoverInvalidatedKey_nullFirstAttempt_retriesWithRegenerate() {
        val calls = mutableListOf<Boolean>()
        val result = KeystoreManager.recoverInvalidatedKey(onWarn = {}) { regenerate ->
            calls.add(regenerate)
            if (!regenerate) null else "repaired"
        }
        assertThat(result).isEqualTo("repaired")
        assertThat(calls).containsExactly(false, true).inOrder()
    }
}
