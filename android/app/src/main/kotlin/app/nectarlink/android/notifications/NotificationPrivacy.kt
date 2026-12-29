// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.notifications

import android.content.Context
import androidx.core.content.edit
import app.nectarlink.core.Notification

internal enum class NotificationPrivacy {
    Off, Icons, Titles, Full;

    fun filter(item: Notification): Notification? = when (this) {
        Off -> null
        Full -> item
        Icons, Titles -> item.copy(
            title = item.title.takeIf { this == Titles },
            appName = if (this == Icons) "" else item.appName,
            text = null, sub = null, actions = emptyList(), image = null,
            live = null, conversation = null, sounded = false,
        )
    }

    companion object {
        private fun prefs(context: Context) = context.getSharedPreferences("notification_privacy", Context.MODE_PRIVATE)
        fun get(context: Context) = entries.firstOrNull { it.name == prefs(context).getString("mode", null) } ?: Titles
        fun set(context: Context, mode: NotificationPrivacy) {
            prefs(context).edit { putString("mode", mode.name) }
            NotificationListener.privacyChanged()
        }
    }
}
