package io.github.prabhu_mishra.momolink

import android.app.AlarmManager
import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.SystemClock
import androidx.core.app.NotificationCompat

class MomoLinkApp : Application() {
    companion object {
        const val CH_LINK = "link"
        const val CH_REMINDERS = "reminders"
    }

    override fun onCreate() {
        super.onCreate()
        Link.init(this)
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(
            NotificationChannel(CH_LINK, "Connection", NotificationManager.IMPORTANCE_MIN).apply {
                description = "Shown while Momo Link stays connected to your PC"
                setShowBadge(false)
            },
        )
        nm.createNotificationChannel(
            NotificationChannel(CH_REMINDERS, "Momo's reminders", NotificationManager.IMPORTANCE_HIGH).apply {
                description = "Task reminders, finished timers and breaks from Momo"
            },
        )
        // Draw widgets right away (also after an app update) from the last state.
        runCatching { io.github.prabhu_mishra.momolink.widget.MomoWidgetReceiver.updateAll(this) }
    }
}

/** Reminder notifications with "Done" and "Snooze 10 min". */
object Alerts {
    const val ACTION_DONE = "io.github.prabhu_mishra.momolink.DONE"
    const val ACTION_SNOOZE = "io.github.prabhu_mishra.momolink.SNOOZE"
    const val ACTION_REPOST = "io.github.prabhu_mishra.momolink.REPOST"

    fun show(context: Context, title: String, body: String, taskId: String?) {
        val id = (title + body + (taskId ?: "")).hashCode()
        fun action(what: String) = PendingIntent.getBroadcast(
            context, id * 31 + what.hashCode(),
            Intent(context, ActionReceiver::class.java).setAction(what)
                .putExtra("id", id).putExtra("title", title).putExtra("body", body).putExtra("taskId", taskId),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val open = PendingIntent.getActivity(
            context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        val n = NotificationCompat.Builder(context, MomoLinkApp.CH_REMINDERS)
            .setSmallIcon(R.drawable.ic_stat_momo)
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(body))
            .setContentIntent(open)
            .setAutoCancel(true)
            .setCategory(NotificationCompat.CATEGORY_REMINDER)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .apply { if (taskId != null) addAction(0, "Done", action(ACTION_DONE)) }
            .addAction(0, "Snooze 10 min", action(ACTION_SNOOZE))
            .build()
        context.getSystemService(NotificationManager::class.java).notify(id, n)
    }
}

class ActionReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        Link.init(context)
        val id = intent.getIntExtra("id", 0)
        val title = intent.getStringExtra("title").orEmpty()
        val body = intent.getStringExtra("body").orEmpty()
        val taskId = intent.getStringExtra("taskId")
        val nm = context.getSystemService(NotificationManager::class.java)
        when (intent.action) {
            Alerts.ACTION_DONE -> {
                nm.cancel(id)
                if (taskId != null) {
                    Link.markDone(taskId)
                    LinkService.send(context, msg("toggle_task", "id" to taskId))
                }
            }
            Alerts.ACTION_SNOOZE -> {
                nm.cancel(id)
                val again = PendingIntent.getBroadcast(
                    context, id,
                    Intent(context, ActionReceiver::class.java).setAction(Alerts.ACTION_REPOST)
                        .putExtra("title", title).putExtra("body", body).putExtra("taskId", taskId),
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                )
                // Inexact is fine for a snooze and needs no special permission.
                context.getSystemService(AlarmManager::class.java).setAndAllowWhileIdle(
                    AlarmManager.ELAPSED_REALTIME_WAKEUP, SystemClock.elapsedRealtime() + 10 * 60_000, again,
                )
            }
            Alerts.ACTION_REPOST -> Alerts.show(context, title, body, taskId)
        }
    }
}

/** Reconnects after a reboot or an app update. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        Link.init(context)
        if (Link.paired) runCatching { LinkService.start(context) }
    }
}
