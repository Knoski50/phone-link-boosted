// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.widget

import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.content.Context
import android.content.res.Configuration
import android.os.Bundle
import android.os.PowerManager
import android.os.SystemClock
import android.text.format.Formatter
import android.view.View
import android.widget.RemoteViews
import app.nectarlink.android.NectarlinkApplication
import app.nectarlink.android.R
import app.nectarlink.android.core.CoreState
import app.nectarlink.core.Transfer
import app.nectarlink.core.TransferDirection
import app.nectarlink.core.TransferStatus

class TransferWidgetProvider : BloomWidget() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        val app = context.applicationContext as? NectarlinkApplication ?: return
        draw(context, manager, ids, app.coreIfInitialized()?.state?.value)
    }

    override fun render(context: Context, id: Int, options: Bundle, state: CoreState?): RemoteViews {
        val pc = Widgets.pcFor(context, id, state)
        val active = running(state).filter { it.deviceId == pc?.id }
        val transfer = active.firstOrNull()
        val percent = transfer?.takeIf { it.total > 0uL }
            ?.let { (it.done.toDouble() / it.total.toDouble() * 100).toInt().coerceIn(0, 100) }
        val dark = context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK ==
            Configuration.UI_MODE_NIGHT_YES
        val accent = context.getColor(if (dark) android.R.color.system_accent1_200 else android.R.color.system_accent1_700)
        val (up, down) = speeds(active)
        return RemoteViews(context.packageName, R.layout.mobsync_transfer_widget).apply {
            setOnClickPendingIntent(R.id.mobsync_widget_root, Widgets.openApp(context))
            setTextViewText(R.id.mobsync_widget_name, pc?.name ?: context.getString(R.string.widget_pc_no_pc))
            setTextViewText(R.id.mobsync_widget_status, context.getString(
                if (pc == null) R.string.widget_pc_tap_to_pair else if (pc.online) R.string.widget_pc_connected
                else R.string.widget_pc_offline,
            ))
            setTextColor(R.id.mobsync_widget_status, accent)
            setTextViewText(R.id.mobsync_widget_file, transfer?.names?.firstOrNull()
                ?: context.getString(R.string.mobsync_no_active_transfer))
            setTextViewText(R.id.mobsync_widget_rates, context.getString(R.string.mobsync_transfer_rates,
                Formatter.formatShortFileSize(context, up), Formatter.formatShortFileSize(context, down)))
            setViewVisibility(R.id.mobsync_widget_rates, if (transfer == null) View.GONE else View.VISIBLE)
            setViewVisibility(R.id.mobsync_widget_progress, if (transfer == null) View.GONE else View.VISIBLE)
            setProgressBar(R.id.mobsync_widget_progress, 100, percent ?: 0, percent == null)
        }
    }

    companion object {
        private var previous = emptyMap<String, ULong>()
        private var rates = emptyMap<String, Long>()
        private var sampledAt = 0L
        private var lastIds = emptySet<String>()

        private fun running(state: CoreState?): List<Transfer> =
            state?.transfers.orEmpty().filter { it.status is TransferStatus.Running }

        @Synchronized
        private fun speeds(active: List<Transfer>): Pair<Long, Long> =
            active.filter { it.direction == TransferDirection.OUTGOING }.sumOf { rates[it.id] ?: 0L } to
                active.filter { it.direction == TransferDirection.INCOMING }.sumOf { rates[it.id] ?: 0L }

        /** Existing transfer events drive this. No service, wake-up alarm or idle timer. */
        @Synchronized
        internal fun transferChanged(context: Context, state: CoreState) {
            val manager = AppWidgetManager.getInstance(context)
            val ids = manager.getAppWidgetIds(ComponentName(context, TransferWidgetProvider::class.java))
            if (ids.isEmpty()) return
            val active = running(state)
            val activeIds = active.mapTo(mutableSetOf()) { it.id }
            val changed = activeIds != lastIds
            if (!changed && (active.isEmpty() || context.getSystemService(PowerManager::class.java)?.isInteractive != true)) return
            val now = SystemClock.elapsedRealtime()
            val elapsed = now - sampledAt
            if (!changed && elapsed < 5000L) return
            rates = active.associate { transfer ->
                val before = previous[transfer.id] ?: transfer.done
                val bytes = if (transfer.done >= before) transfer.done - before else 0uL
                transfer.id to (bytes.toDouble() * 1000.0 / elapsed.coerceAtLeast(1)).toLong()
            }
            previous = active.associate { it.id to it.done }
            sampledAt = now
            lastIds = activeIds
            TransferWidgetProvider().draw(context, manager, ids, state)
        }
    }
}
