package com.kanhaji.singularity.feature.notification

import android.app.Notification
import android.os.Build
import android.os.Bundle
import android.service.notification.StatusBarNotification

data class ExtractedNotification(
    val title: String,
    val text: String,
    val isSensitive: Boolean,
    val isRedacted: Boolean
)

object NotificationTextExtractor {

    fun extract(sbn: StatusBarNotification): ExtractedNotification? {
        val extras = sbn.notification.extras ?: return null
        val isTest = extras.getBoolean("singularity_test_notif", false)
        if (sbn.isOngoing && !isTest) return null

        val title = extras.getCharSequence(Notification.EXTRA_TITLE)?.toString()
        val bigTitle = extras.getCharSequence(Notification.EXTRA_TITLE_BIG)?.toString()
        val text = extras.getCharSequence(Notification.EXTRA_TEXT)?.toString()
        val bigText = extras.getCharSequence(Notification.EXTRA_BIG_TEXT)?.toString()
        val subText = extras.getCharSequence(Notification.EXTRA_SUB_TEXT)?.toString()
        val msgTexts = readMessageTexts(extras)

        return extractFromFields(
            title = title,
            bigTitle = bigTitle,
            text = text,
            bigText = bigText,
            subText = subText,
            messageTexts = msgTexts,
            visibility = sbn.notification.visibility,
            allowEmpty = isTest
        )
    }

    @Suppress("DEPRECATION")
    private fun readMessageTexts(extras: Bundle): List<String> {
        val raw = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            extras.getParcelableArray(Notification.EXTRA_MESSAGES, Bundle::class.java)
        } else {
            extras.getParcelableArray(Notification.EXTRA_MESSAGES)?.filterIsInstance<Bundle>()?.toTypedArray()
        } ?: return emptyList()
        return raw.mapNotNull { it.getCharSequence("text")?.toString()?.trim()?.takeIf(String::isNotEmpty) }
    }

    internal fun isRedactedPlaceholder(text: String): Boolean {
        val norm = text.trim().lowercase()
        if (norm.isEmpty()) return false
        return norm == "sensitive notification content hidden" ||
            norm == "contents hidden" ||
            norm == "hidden content" ||
            norm.contains("sensitive notification content")
    }

    internal fun extractFromFields(
        title: String?,
        bigTitle: String?,
        text: String?,
        bigText: String?,
        subText: String?,
        messageTexts: List<String>,
        visibility: Int,
        allowEmpty: Boolean = false
    ): ExtractedNotification? {
        val resolvedTitle = listOf(title, bigTitle)
            .firstNotNullOfOrNull { it?.trim()?.takeIf(String::isNotEmpty) } ?: ""
        val latestMsg = messageTexts.lastOrNull()?.trim()?.takeIf(String::isNotEmpty)
        val resolvedText = listOf(latestMsg, bigText, text, subText)
            .firstNotNullOfOrNull { it?.trim()?.takeIf(String::isNotEmpty) } ?: ""

        if (!allowEmpty && resolvedTitle.isEmpty() && resolvedText.isEmpty()) return null

        val redacted = isRedactedPlaceholder(resolvedText) ||
            isRedactedPlaceholder(text ?: "") ||
            (visibility == Notification.VISIBILITY_SECRET && resolvedTitle.isNotEmpty() && resolvedText.isEmpty())
        val sensitive = visibility == Notification.VISIBILITY_SECRET || redacted

        return ExtractedNotification(
            title = resolvedTitle,
            text = resolvedText,
            isSensitive = sensitive,
            isRedacted = redacted
        )
    }
}
