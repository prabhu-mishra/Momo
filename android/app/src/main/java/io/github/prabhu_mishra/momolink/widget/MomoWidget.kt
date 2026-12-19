package io.github.prabhu_mishra.momolink.widget

import android.content.Context
import android.os.SystemClock
import android.widget.RemoteViews
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.glance.GlanceId
import androidx.glance.GlanceModifier
import androidx.glance.Image
import androidx.glance.ImageProvider
import androidx.glance.action.ActionParameters
import androidx.glance.action.actionParametersOf
import androidx.glance.action.actionStartActivity
import androidx.glance.action.clickable
import androidx.glance.appwidget.AndroidRemoteViews
import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.GlanceAppWidgetReceiver
import androidx.glance.appwidget.SizeMode
import androidx.glance.appwidget.action.ActionCallback
import androidx.glance.appwidget.action.actionRunCallback
import androidx.glance.appwidget.cornerRadius
import androidx.glance.appwidget.provideContent
import androidx.glance.background
import androidx.glance.layout.Alignment
import androidx.glance.layout.Box
import androidx.glance.layout.Column
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.height
import androidx.glance.layout.padding
import androidx.glance.layout.size
import androidx.glance.layout.width
import androidx.glance.text.FontWeight
import androidx.glance.text.Text
import androidx.glance.text.TextStyle
import androidx.glance.unit.ColorProvider
import io.github.prabhu_mishra.momolink.Link
import io.github.prabhu_mishra.momolink.LinkService
import io.github.prabhu_mishra.momolink.MainActivity
import io.github.prabhu_mishra.momolink.MomoState
import io.github.prabhu_mishra.momolink.R
import io.github.prabhu_mishra.momolink.focusLabel
import io.github.prabhu_mishra.momolink.msg

private val Cream = ColorProvider(Color(0xFFFFF6F1))
private val Cocoa = ColorProvider(Color(0xFF4B3431))
private val Soft = ColorProvider(Color(0xFF7D625C))
private val Rose = ColorProvider(Color(0xFFB8625E))
private val Chip = ColorProvider(Color(0xFFF6D3CC))

private val TaskKey = ActionParameters.Key<String>("task")

/** Home-screen widget: timer (ticking on its own), Start/Pause, and 3 tasks to tick. */
class MomoWidget : GlanceAppWidget() {
    override val sizeMode = SizeMode.Exact

    override suspend fun provideGlance(context: Context, id: GlanceId) {
        Link.init(context)
        val state = Link.lastState()
        provideContent { Content(context, state) }
    }

    @Composable
    private fun Content(context: Context, state: MomoState?) {
        Column(
            GlanceModifier.fillMaxSize().background(Cream).cornerRadius(24.dp).padding(14.dp)
                .clickable(actionStartActivity<MainActivity>()),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, modifier = GlanceModifier.fillMaxWidth()) {
                Image(ImageProvider(R.drawable.momo_face), "Momo", GlanceModifier.size(34.dp).cornerRadius(17.dp))
                Spacer(GlanceModifier.width(8.dp))
                Column(GlanceModifier.defaultWeight()) {
                    Text("Momo", style = TextStyle(color = Cocoa, fontWeight = FontWeight.Bold, fontSize = 15.sp))
                    Text(
                        if (state == null) "Open the app to pair" else "${state.doneToday} done · ${focusLabel(state.focusMin)} focus",
                        style = TextStyle(color = Soft, fontSize = 11.sp),
                        maxLines = 1,
                    )
                }
            }
            if (state == null) return@Column
            Spacer(GlanceModifier.height(8.dp))
            Row(verticalAlignment = Alignment.CenterVertically, modifier = GlanceModifier.fillMaxWidth()) {
                Box(GlanceModifier.defaultWeight()) {
                    val t = state.timer
                    if (t == null) {
                        Text("No timer", style = TextStyle(color = Soft, fontSize = 15.sp))
                    } else {
                        AndroidRemoteViews(chronometer(context, t.msNow(), t.running, t.countsUp))
                    }
                }
                Box(
                    GlanceModifier.background(Chip).cornerRadius(16.dp).padding(horizontal = 14.dp, vertical = 7.dp)
                        .clickable(actionRunCallback<TimerToggle>()),
                ) {
                    Text(
                        when {
                            state.timer == null -> "▶ Start"
                            state.timer.running -> "⏸ Pause"
                            else -> "▶ Resume"
                        },
                        style = TextStyle(color = Cocoa, fontWeight = FontWeight.Bold, fontSize = 13.sp),
                    )
                }
            }
            Spacer(GlanceModifier.height(6.dp))
            if (state.today.isEmpty()) {
                Text("Nothing left for today ♡", style = TextStyle(color = Soft, fontSize = 13.sp))
            }
            state.today.take(3).forEach { task ->
                Row(
                    GlanceModifier.fillMaxWidth().padding(vertical = 4.dp)
                        .clickable(actionRunCallback<TickTask>(actionParametersOf(TaskKey to task.id))),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("○", style = TextStyle(color = if (task.high) Rose else Soft, fontSize = 15.sp))
                    Spacer(GlanceModifier.width(8.dp))
                    Text(task.title, style = TextStyle(color = Cocoa, fontSize = 13.sp), maxLines = 1, modifier = GlanceModifier.defaultWeight())
                    Text(
                        if (task.overdue) "overdue" else task.time,
                        style = TextStyle(color = if (task.overdue) Rose else Soft, fontSize = 11.sp),
                    )
                }
            }
        }
    }

    private fun chronometer(context: Context, ms: Long, running: Boolean, up: Boolean): RemoteViews =
        RemoteViews(context.packageName, R.layout.widget_chrono).apply {
            val now = SystemClock.elapsedRealtime()
            val base = if (up) now - ms else now + ms
            setChronometer(R.id.chrono, base, null, running)
            setChronometerCountDown(R.id.chrono, !up)
        }
}

class MomoWidgetReceiver : GlanceAppWidgetReceiver() {
    override val glanceAppWidget: GlanceAppWidget = MomoWidget()
}

class TimerToggle : ActionCallback {
    override suspend fun onAction(context: Context, glanceId: GlanceId, parameters: ActionParameters) {
        LinkService.send(context, msg("timer", "action" to "toggle"))
    }
}

class TickTask : ActionCallback {
    override suspend fun onAction(context: Context, glanceId: GlanceId, parameters: ActionParameters) {
        val id = parameters[TaskKey] ?: return
        Link.init(context)
        Link.markDone(id)
        LinkService.send(context, msg("toggle_task", "id" to id))
    }
}
