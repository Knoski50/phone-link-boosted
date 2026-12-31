// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.notifications

import android.annotation.SuppressLint
import android.app.NotificationManager
import android.content.Context
import androidx.core.app.NotificationCompat
import app.nectarlink.android.R
import app.nectarlink.android.widget.Widgets

/** Native group for MobSync activity. Service and transfer actions stay on their own cards. */
internal object ActivityNotificationGroup {
    const val KEY = "mobsync.activity"
    private const val SUMMARY_ID = 0x4d530113
    private val activity = linkedMapOf<String, String>()
    private val transfers = mutableSetOf<Int>()
    private var shown: List<String>? = null

    @Synchronized
    fun update(context: Context, channel: String, kind: String, text: String?) {
        if (text == null) activity.remove(kind) else activity[kind] = text
        refresh(context, channel)
    }

    @Synchronized
    fun transfer(context: Context, channel: String, id: Int, active: Boolean) {
        if (active) transfers.add(id) else transfers.remove(id)
        refresh(context, channel)
    }

    @SuppressLint("MissingPermission")
    private fun refresh(context: Context, channel: String) {
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        if (!manager.areNotificationsEnabled()) {
            shown = null
            return
        }
        val connection = activity["connection"]
        val features = activity.filterKeys { it != "connection" }.values.toList() +
            if (transfers.isEmpty()) emptyList() else listOf(context.getString(R.string.mobsync_notification_transfers))
        val lines = listOfNotNull(connection) + features
        if (lines == shown) return
        if (lines.isEmpty()) {
            manager.cancel(SUMMARY_ID)
        } else {
            // Prefer the silent existing connection channel when it exists.
            val summaryChannel = ConnectionChannel.takeIf { manager.getNotificationChannel(it) != null } ?: channel
            val title = if (connection != null) "MobSync · $connection" else context.getString(R.string.app_name)
            val style = NotificationCompat.InboxStyle()
            for (line in lines) style.addLine(line)
            val summary = NotificationCompat.Builder(context, summaryChannel)
                .setSmallIcon(R.drawable.ic_notification)
                .setGroup(KEY)
                .setGroupSummary(true)
                .setGroupAlertBehavior(NotificationCompat.GROUP_ALERT_CHILDREN)
                .setContentTitle(title)
                .setContentText(features.joinToString(" · ").ifEmpty { connection.orEmpty() })
                .setStyle(style)
                .setContentIntent(Widgets.openApp(context))
                .setOnlyAlertOnce(true)
                .setShowWhen(false)
                .setOngoing(true)
                .setSilent(true)
                .build()
            if (runCatching { manager.notify(SUMMARY_ID, summary) }.isFailure) return
        }
        shown = lines
    }

    private const val ConnectionChannel = "connection"
}
