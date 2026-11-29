package com.kanhaji.singularity.feature.notification

import android.app.Notification
import com.google.common.truth.Truth.assertThat
import org.junit.Test

class NotificationTextExtractorTest {

    @Test
    fun extractFromFields_prefersLatestMessagingStyleMessageOverSummaryText() {
        val res = NotificationTextExtractor.extractFromFields(
            title = "Messages",
            bigTitle = null,
            text = "2 new messages",
            bigText = null,
            subText = null,
            messageTexts = listOf("Hey", "Your OTP is 749201"),
            visibility = Notification.VISIBILITY_PRIVATE
        )
        assertThat(res).isNotNull()
        assertThat(res!!.title).isEqualTo("Messages")
        assertThat(res.text).isEqualTo("Your OTP is 749201")
        assertThat(res.isRedacted).isFalse()
    }

    @Test
    fun extractFromFields_detectsSensitiveContentHiddenPlaceholder() {
        val res = NotificationTextExtractor.extractFromFields(
            title = "HDFC Bank",
            bigTitle = null,
            text = "Sensitive notification content hidden",
            bigText = null,
            subText = null,
            messageTexts = emptyList(),
            visibility = Notification.VISIBILITY_PRIVATE
        )
        assertThat(res).isNotNull()
        assertThat(res!!.isRedacted).isTrue()
        assertThat(res.isSensitive).isTrue()
    }

    @Test
    fun extractFromFields_flagsVisibilitySecretEvenWithPlainText() {
        val res = NotificationTextExtractor.extractFromFields(
            title = "GitHub",
            bigTitle = null,
            text = "582910 is your authentication code",
            bigText = null,
            subText = null,
            messageTexts = emptyList(),
            visibility = Notification.VISIBILITY_SECRET
        )
        assertThat(res).isNotNull()
        assertThat(res!!.isSensitive).isTrue()
        assertThat(res.isRedacted).isFalse()
        assertThat(res.text).isEqualTo("582910 is your authentication code")
    }

    @Test
    fun extractFromFields_emptyTitleAndText_returnsNull() {
        val res = NotificationTextExtractor.extractFromFields(
            title = "  ",
            bigTitle = null,
            text = "",
            bigText = null,
            subText = null,
            messageTexts = emptyList(),
            visibility = Notification.VISIBILITY_PUBLIC
        )
        assertThat(res).isNull()
    }
}
