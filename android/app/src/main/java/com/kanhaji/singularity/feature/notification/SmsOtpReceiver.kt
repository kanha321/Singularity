package com.kanhaji.singularity.feature.notification

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.provider.Telephony
import android.util.Log

object SmsMessageHelper {
    fun combineParts(sender: String?, bodies: List<String>): Pair<String, String>? {
        val combinedBody = bodies.joinToString(separator = "") { it }.trim()
        if (combinedBody.isEmpty()) return null
        val cleanSender = sender?.trim()?.takeIf { it.isNotEmpty() } ?: "SMS"
        return cleanSender to combinedBody
    }
}

class SmsOtpReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Telephony.Sms.Intents.SMS_RECEIVED_ACTION) return
        try {
            val messages = Telephony.Sms.Intents.getMessagesFromIntent(intent)
            if (messages.isNullOrEmpty()) return
            val sender = messages.firstOrNull()?.displayOriginatingAddress
            val bodies = messages.mapNotNull { it.displayMessageBody }
            val (cleanSender, body) = SmsMessageHelper.combineParts(sender, bodies) ?: return
            PhoneNotificationTracker.onSmsReceived(cleanSender, body)
        } catch (e: Exception) {
            Log.w("SmsOtpReceiver", "Failed reading SMS broadcast: ${e.message}")
        }
    }
}
