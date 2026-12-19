package io.github.prabhu_mishra.momolink

import android.content.Context
import android.content.SharedPreferences
import android.net.Uri
import android.os.SystemClock
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import org.json.JSONArray
import org.json.JSONObject

data class TaskItem(val id: String, val title: String, val time: String, val high: Boolean, val overdue: Boolean)

data class NextItem(val id: String, val title: String, val whenLabel: String)

/** A timer as Momo last reported it; [msNow] keeps it ticking on the device. */
data class TimerInfo(
    val kind: String,
    val ms: Long,
    val running: Boolean,
    val paused: Boolean,
    val receivedAt: Long,
    /** Full length (pomodoro phase or countdown); 0 for a stopwatch. */
    val total: Long = 0,
) {
    fun progress(now: Long = SystemClock.elapsedRealtime()): Float =
        if (total <= 0) 0f else (1f - msNow(now).toFloat() / total).coerceIn(0f, 1f)

    val countsUp get() = kind == "stopwatch"

    fun msNow(now: Long = SystemClock.elapsedRealtime()): Long {
        if (!running) return ms
        val passed = now - receivedAt
        return if (countsUp) ms + passed else (ms - passed).coerceAtLeast(0)
    }

    val label
        get() = when (kind) {
            "focus" -> "Focus"
            "shortBreak" -> "Short break"
            "longBreak" -> "Long break"
            "countdown" -> "Countdown"
            else -> "Stopwatch"
        }
}

data class MomoState(
    val timer: TimerInfo?,
    val today: List<TaskItem>,
    val upcoming: List<NextItem>,
    val doneToday: Int,
    val focusMin: Int,
    val streak: Int,
    val mood: String,
    val away: Boolean,
    val focus: Boolean,
    /** Wall-clock time Momo sent this state. */
    val updatedAt: Long = 0,
)

enum class Conn { Unpaired, Pairing, Connecting, Online, Offline }

data class LinkUi(
    val conn: Conn = Conn.Unpaired,
    val pc: String = "",
    val state: MomoState? = null,
    /** A short message to show once (task added, pairing failed…). */
    val message: String? = null,
    val messageId: Long = 0,
)

/** What the pairing QR (momo://pair?…) carries. */
data class PairInfo(val hosts: List<String>, val port: Int, val fingerprint: String, val code: String, val name: String)

fun formatMs(ms: Long): String {
    val total = (ms + 999) / 1000
    val h = total / 3600
    val m = (total % 3600) / 60
    val s = total % 60
    return if (h > 0) "%d:%02d:%02d".format(h, m, s) else "%02d:%02d".format(m, s)
}

fun focusLabel(min: Int) = if (min >= 60) "${min / 60}h ${min % 60}m" else "${min}m"

/** Everything the app knows about its PC, shared by the service, UI and widget. */
object Link {
    private lateinit var prefs: SharedPreferences
    private val _theme = MutableStateFlow("auto")
    /** "auto" (follow the phone), "day" or "night". */
    val themeFlow: StateFlow<String> = _theme
    var theme: String
        get() = _theme.value
        set(v) {
            prefs.edit().putString("theme", v).apply()
            _theme.value = v
            widgets()
        }

    private val _ui = MutableStateFlow(LinkUi())
    val ui: StateFlow<LinkUi> = _ui

    private lateinit var app: Context

    /** Redraws the home-screen widgets (theme, mood or connection changed). */
    private fun widgets() {
        if (::app.isInitialized) runCatching { io.github.prabhu_mishra.momolink.widget.MomoWidgetReceiver.updateAll(app) }
    }

    fun init(context: Context) {
        if (::prefs.isInitialized) return
        app = context.applicationContext
        prefs = context.getSharedPreferences("link", Context.MODE_PRIVATE)
        _theme.value = prefs.getString("theme", "auto") ?: "auto"
        _ui.value = LinkUi(
            conn = if (paired) Conn.Offline else Conn.Unpaired,
            pc = pcName,
            state = lastState(),
        )
    }

    // ---- pairing ------------------------------------------------------------------------

    val paired get() = prefs.getString("token", null) != null
    val hosts: List<String> get() = prefs.getString("hosts", "")!!.split(',').filter { it.isNotBlank() }
    val port get() = prefs.getInt("port", 47800)
    val fingerprint get() = prefs.getString("fp", "")!!
    val token get() = prefs.getString("token", "")!!
    val pcName get() = prefs.getString("pc", "")!!

    fun parsePairUri(text: String): PairInfo? {
        val uri = runCatching { Uri.parse(text.trim()) }.getOrNull() ?: return null
        if (uri.scheme != "momo" || uri.host != "pair") return null
        val hosts = uri.getQueryParameter("h")?.split(',')?.filter { it.isNotBlank() }.orEmpty()
        val fp = uri.getQueryParameter("fp").orEmpty().lowercase()
        val code = uri.getQueryParameter("c").orEmpty()
        val port = uri.getQueryParameter("p")?.toIntOrNull() ?: 47800
        if (hosts.isEmpty() || fp.length != 64 || code.isEmpty()) return null
        return PairInfo(hosts, port, fp, code, uri.getQueryParameter("n").orEmpty())
    }

    /** Remembers the PC from a QR before pairing finishes (no token yet). */
    fun rememberPc(info: PairInfo) {
        prefs.edit().putString("hosts", info.hosts.joinToString(",")).putInt("port", info.port)
            .putString("fp", info.fingerprint).putString("pc", info.name).apply()
    }

    fun savePaired(token: String, deviceId: String, pc: String) {
        prefs.edit().putString("token", token).putString("deviceId", deviceId).putString("pc", pc).apply()
    }

    /** The PC tells us its current addresses on every connection. */
    fun moveHostFirst(host: String) {
        val list = listOf(host) + hosts.filter { it != host }
        prefs.edit().putString("hosts", list.joinToString(",")).apply()
    }

    fun forget() {
        prefs.edit().clear().apply()
        _ui.value = LinkUi(conn = Conn.Unpaired)
    }

    // ---- per-device settings ------------------------------------------------------------

    var alerts: String
        get() = prefs.getString("alerts", "away")!!
        set(v) = prefs.edit().putString("alerts", v).apply()
    var sendBattery: Boolean
        get() = prefs.getBoolean("sendBattery", true)
        set(v) = prefs.edit().putBoolean("sendBattery", v).apply()
    var sendCalls: Boolean
        get() = prefs.getBoolean("sendCalls", false)
        set(v) = prefs.edit().putBoolean("sendCalls", v).apply()
    var notifEnabled: Boolean
        get() = prefs.getBoolean("notifEnabled", true)
        set(v) = prefs.edit().putBoolean("notifEnabled", v).apply()
    /** Every app's notifications go to the PC (the default), not only the picked ones. */
    var notifAll: Boolean
        get() = prefs.getBoolean("notifAll", true)
        set(v) = prefs.edit().putBoolean("notifAll", v).apply()
    /** Package names whose notifications go to the PC when not all apps do. */
    var notifApps: Set<String>
        get() = prefs.getStringSet("notifApps", emptySet())!!.toSet()
        set(v) = prefs.edit().putStringSet("notifApps", v).apply()
    var clipReceive: Boolean
        get() = prefs.getBoolean("clipReceive", true)
        set(v) = prefs.edit().putBoolean("clipReceive", v).apply()
    var dndFocus: Boolean
        get() = prefs.getBoolean("dndFocus", false)
        set(v) = prefs.edit().putBoolean("dndFocus", v).apply()

    // ---- state ------------------------------------------------------------------------

    fun setConn(conn: Conn, pc: String? = null) {
        val was = _ui.value.conn
        _ui.update { it.copy(conn = conn, pc = pc ?: it.pc) }
        // Online ↔ offline changes Momo's face on the widget.
        if ((was == Conn.Online) != (conn == Conn.Online)) widgets()
    }

    fun say(message: String) = _ui.update { it.copy(message = message, messageId = it.messageId + 1) }

    fun setState(json: JSONObject) {
        val now = SystemClock.elapsedRealtime()
        val wall = System.currentTimeMillis()
        prefs.edit().putString("state", json.toString()).putLong("stateAt", now).putLong("stateWall", wall).apply()
        _ui.update { it.copy(state = parseState(json, now, wall)) }
    }

    /** The last state, so the widget and app show something while offline. */
    fun lastState(): MomoState? {
        val text = prefs.getString("state", null) ?: return null
        // A saved state from before a reboot can't keep counting: show it as stopped.
        val at = prefs.getLong("stateAt", 0).takeIf { it <= SystemClock.elapsedRealtime() } ?: SystemClock.elapsedRealtime()
        return runCatching { parseState(JSONObject(text), at, prefs.getLong("stateWall", 0)) }.getOrNull()
    }

    private fun parseState(o: JSONObject, receivedAt: Long, wall: Long): MomoState {
        val t = o.optJSONObject("timer")
        val timer = t?.let {
            TimerInfo(
                kind = it.optString("kind"),
                ms = it.optLong("ms"),
                running = it.optBoolean("running"),
                paused = it.optBoolean("paused"),
                receivedAt = receivedAt,
                total = it.optLong("total"),
            )
        }
        val today = (o.optJSONArray("today") ?: JSONArray()).objects().map {
            TaskItem(
                id = it.optString("id"),
                title = it.optString("title"),
                time = it.optString("time"),
                high = it.optString("priority") == "high",
                overdue = it.optBoolean("overdue"),
            )
        }
        val upcoming = (o.optJSONArray("upcoming") ?: JSONArray()).objects().map {
            NextItem(it.optString("id"), it.optString("title"), it.optString("when"))
        }
        return MomoState(
            timer = timer,
            today = today,
            upcoming = upcoming,
            doneToday = o.optInt("doneToday"),
            focusMin = o.optInt("focusMin"),
            streak = o.optInt("streak"),
            mood = o.optString("mood", "idle"),
            away = o.optBoolean("away"),
            focus = o.optBoolean("focus"),
            updatedAt = wall,
        )
    }

    /** Optimistically ticks a task off so taps feel instant; Momo's next state confirms it. */
    fun markDone(taskId: String) = _ui.update { ui ->
        val s = ui.state ?: return@update ui
        ui.copy(state = s.copy(today = s.today.filter { it.id != taskId }, doneToday = s.doneToday + 1))
    }
}

fun JSONArray.objects(): List<JSONObject> = (0 until length()).mapNotNull { optJSONObject(it) }

fun msg(type: String, vararg pairs: Pair<String, Any?>): String =
    JSONObject().apply {
        put("type", type)
        pairs.forEach { (k, v) -> put(k, v) }
    }.toString()

/** Momo's expression, shared by the app and the widget. */
object Mood {
    val art = mapOf(
        "idle" to R.drawable.momo_idle, "happy" to R.drawable.momo_happy,
        "pout" to R.drawable.momo_pout, "sleepy" to R.drawable.momo_sleepy,
    )
    val line = mapOf(
        "idle" to "Right here with you ✿",
        "happy" to "You're on a roll ♡",
        "pout" to "Hey… you forgot about me",
        "sleepy" to "Zzz… see you back at the PC",
    )

    /** Sleepy while the PC is out of reach or you're away from it. */
    fun of(ui: LinkUi, s: MomoState) =
        if (ui.conn == Conn.Offline || ui.conn == Conn.Unpaired || s.away) "sleepy" else s.mood.takeIf { it in art } ?: "idle"
}
