package io.github.prabhu_mishra.momolink.widget

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.SystemClock
import android.view.View
import android.widget.RemoteViews
import io.github.prabhu_mishra.momolink.Link
import io.github.prabhu_mishra.momolink.LinkService
import io.github.prabhu_mishra.momolink.MainActivity
import io.github.prabhu_mishra.momolink.Mood
import io.github.prabhu_mishra.momolink.R
import io.github.prabhu_mishra.momolink.focusLabel
import io.github.prabhu_mishra.momolink.formatMs
import io.github.prabhu_mishra.momolink.msg

/**
 * Home-screen widget: Momo's timer (ticking on its own via Chronometer),
 * Start/Pause, and the next 3 tasks to tick. Plain RemoteViews, so it needs
 * no background jobs (some phones, like MIUI, hold those back).
 */
class MomoWidgetReceiver : AppWidgetProvider() {

    companion object {
        private const val ACTION_TOGGLE = "io.github.prabhu_mishra.momolink.WIDGET_TOGGLE"
        private const val ACTION_TICK = "io.github.prabhu_mishra.momolink.WIDGET_TICK"
        private val ROWS = listOf(
            Row(R.id.task1, R.id.task1_dot, R.id.task1_title, R.id.task1_time),
            Row(R.id.task2, R.id.task2_dot, R.id.task2_title, R.id.task2_time),
            Row(R.id.task3, R.id.task3_dot, R.id.task3_title, R.id.task3_time),
        )

        /** Redraws every Momo widget from the last state Momo sent. */
        fun updateAll(context: Context) {
            val mgr = AppWidgetManager.getInstance(context)
            val ids = mgr.getAppWidgetIds(ComponentName(context, MomoWidgetReceiver::class.java))
            if (ids.isNotEmpty()) mgr.updateAppWidget(ids, build(context))
        }

        /** The widget's colours: follows the app's Day / Night / Auto choice. */
        private class Paint(val context: Context, val v: RemoteViews) {
            val mode = Link.theme

            private fun pick(auto: Int, day: Int, night: Int) = when (mode) {
                "day" -> day
                "night" -> night
                else -> auto
            }

            /** Sets a text colour; in Auto the launcher resolves it, so it follows the phone live. */
            fun text(id: Int, auto: Int, day: Int, night: Int) {
                val res = pick(auto, day, night)
                if (Build.VERSION.SDK_INT >= 31) v.setColorStateList(id, "setTextColor", res)
                else v.setTextColor(id, context.getColor(res))
            }

            fun bg(id: Int, auto: Int, day: Int, night: Int) = v.setInt(id, "setBackgroundResource", pick(auto, day, night))

            fun main(id: Int) = text(id, R.color.widget_text, R.color.widget_day_text, R.color.widget_night_text)
            fun soft(id: Int) = text(id, R.color.widget_soft, R.color.widget_day_soft, R.color.widget_night_soft)
            fun accent(id: Int) = text(id, R.color.widget_accent, R.color.widget_day_accent, R.color.widget_night_accent)
        }

        private fun build(context: Context): RemoteViews {
            Link.init(context)
            val ui = Link.ui.value
            val state = ui.state ?: Link.lastState()
            val v = RemoteViews(context.packageName, R.layout.widget_card)
            val p = Paint(context, v)
            p.bg(R.id.root, R.drawable.widget_bg, R.drawable.widget_bg_day, R.drawable.widget_bg_night)
            p.bg(R.id.face, R.drawable.widget_face, R.drawable.widget_face_day, R.drawable.widget_face_night)
            p.bg(R.id.toggle, R.drawable.widget_chip, R.drawable.widget_chip_day, R.drawable.widget_chip_night)
            p.text(R.id.toggle, R.color.widget_chip_text, R.color.widget_day_chip_text, R.color.widget_night_chip_text)
            listOf(R.id.name, R.id.chrono).forEach(p::main)
            listOf(R.id.subtitle, R.id.no_timer, R.id.stats, R.id.empty).forEach(p::soft)
            ROWS.forEach { p.main(it.title) }
            v.setOnClickPendingIntent(
                R.id.root,
                PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE),
            )
            if (state == null) {
                v.setTextViewText(R.id.subtitle, if (Link.paired) "Waiting for Momo…" else "Open the app to pair")
                v.setViewVisibility(R.id.timer_row, View.GONE)
                ROWS.forEach { v.setViewVisibility(it.root, View.GONE) }
                return v
            }
            v.setViewVisibility(R.id.timer_row, View.VISIBLE)
            // Same face and line as the app: sleepy while the PC is out of reach.
            val mood = Mood.of(ui, state)
            v.setImageViewResource(R.id.mood, Mood.art[mood] ?: R.drawable.momo_idle)
            v.setContentDescription(R.id.mood, "Momo looks $mood")
            v.setTextViewText(R.id.subtitle, Mood.line[mood].orEmpty())
            v.setViewVisibility(R.id.stats, View.VISIBLE)
            v.setTextViewText(R.id.stats, "${state.doneToday} done today · ${focusLabel(state.focusMin)} focus")

            val t = state.timer
            if (t == null) {
                v.setViewVisibility(R.id.chrono, View.GONE)
                v.setViewVisibility(R.id.no_timer, View.VISIBLE)
                v.setTextViewText(R.id.no_timer, "25:00")
            } else if (!t.running) {
                // A stopped Chronometer drifts each time the launcher redraws
                // it, so a paused timer is plain text.
                v.setViewVisibility(R.id.chrono, View.GONE)
                v.setViewVisibility(R.id.no_timer, View.VISIBLE)
                v.setTextViewText(R.id.no_timer, formatMs(t.msNow(SystemClock.elapsedRealtime())))
                p.main(R.id.no_timer)
            } else {
                v.setViewVisibility(R.id.chrono, View.VISIBLE)
                v.setViewVisibility(R.id.no_timer, View.GONE)
                val now = SystemClock.elapsedRealtime()
                val ms = t.msNow(now)
                v.setChronometer(R.id.chrono, if (t.countsUp) now - ms else now + ms, null, t.running)
                v.setChronometerCountDown(R.id.chrono, !t.countsUp)
            }
            v.setTextViewText(
                R.id.toggle,
                when {
                    t == null -> "▶ Start"
                    t.running -> "⏸ Pause"
                    else -> "▶ Resume"
                },
            )
            v.setOnClickPendingIntent(R.id.toggle, broadcast(context, ACTION_TOGGLE, null, 1))

            v.setViewVisibility(R.id.empty, if (state.today.isEmpty()) View.VISIBLE else View.GONE)
            ROWS.forEachIndexed { i, row ->
                val task = state.today.getOrNull(i)
                if (task == null) {
                    v.setViewVisibility(row.root, View.GONE)
                    return@forEachIndexed
                }
                v.setViewVisibility(row.root, View.VISIBLE)
                v.setTextViewText(row.title, task.title)
                v.setTextViewText(row.time, if (task.overdue) "overdue" else task.time)
                if (task.overdue) p.accent(row.time) else p.soft(row.time)
                if (task.high) p.accent(row.dot) else p.soft(row.dot)
                v.setOnClickPendingIntent(row.root, broadcast(context, ACTION_TICK, task.id, 10 + i))
            }
            return v
        }

        private fun broadcast(context: Context, action: String, taskId: String?, code: Int) =
            PendingIntent.getBroadcast(
                context, code,
                Intent(context, MomoWidgetReceiver::class.java).setAction(action).putExtra("taskId", taskId),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
    }

    private data class Row(val root: Int, val dot: Int, val title: Int, val time: Int)

    override fun onUpdate(context: Context, mgr: AppWidgetManager, ids: IntArray) {
        mgr.updateAppWidget(ids, build(context))
    }

    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            ACTION_TOGGLE -> LinkService.send(context, msg("timer", "action" to "toggle"))
            ACTION_TICK -> {
                val id = intent.getStringExtra("taskId") ?: return
                Link.init(context)
                Link.markDone(id)
                updateAll(context)
                LinkService.send(context, msg("toggle_task", "id" to id))
            }
            else -> super.onReceive(context, intent)
        }
    }
}
