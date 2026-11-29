package com.kanhaji.singularity.feature.notification

import com.google.common.truth.Truth.assertThat
import org.junit.Test

class SmsMessageHelperTest {

    @Test
    fun combineParts_multipartSms_joinsBodyAndUsesSender() {
        val res = SmsMessageHelper.combineParts("VM-HDFCBK", listOf("Your OTP is ", "749201."))
        assertThat(res).isEqualTo("VM-HDFCBK" to "Your OTP is 749201.")
    }

    @Test
    fun combineParts_blankBody_returnsNull() {
        assertThat(SmsMessageHelper.combineParts("Sender", listOf("   ", ""))).isNull()
    }
}
