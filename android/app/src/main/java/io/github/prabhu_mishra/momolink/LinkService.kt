package io.github.prabhu_mishra.momolink

import android.Manifest
import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.Network
import android.os.BatteryManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.telephony.PhoneStateListener
import android.telephony.TelephonyCallback
import android.telephony.TelephonyManager
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import androidx.lifecycle.LifecycleService
import io.github.prabhu_mishra.momolink.widget.MomoWidgetReceiver
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.json.JSONObject
import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.util.concurrent.TimeUnit
import javax.net.ssl.SSLContext
import javax.net.ssl.X509TrustManager

/**
 * Keeps one encrypted WebSocket open to Momo on the PC. Tries each address
 * the PC gave (Wi-Fi first, then Tailscale), reconnects with backoff and right
 * away when the network changes. Everything runs on the main looper.
 */
class LinkService : LifecycleService() {

    companion object {
        const val ACTION_PAIR = "pair"
        const val ACTION_SEND = "send"
        const val ACTION_PREFS = "prefs"
        const val ACTION_STOP = "stop"
        const val EXTRA_TEXT = "text"
        private const val ONGOING_ID = 1

        fun start(context: Context, action: String? = null, text: String? = null) {
            val i = Intent(context, LinkService::class.java).setAction(action)
            if (text != null) i.putExtra(EXTRA_TEXT, text)
            ContextCompat.startForegroundService(context, i)
        }

        /** Sends now when connected, otherwise queues it for the next connection. */
        fun send(context: Context, text: String) = start(context, ACTION_SEND, text)

        @Volatile private var instance: LinkService? = null

        /** For things only worth sending live (phone notifications): never queued. */
        fun sendIfOnline(text: String): Boolean {
            val svc = instance ?: return false
            if (!svc.online) return false
            svc.main.post { if (svc.online) svc.ws?.send(text) }
            return true
        }
    }

    private val main = Handler(Looper.getMainLooper())
    @Volatile private var ws: WebSocket? = null
    private var client: OkHttpClient? = null
    private var hostIndex = 0
    private var backoffMs = 1000L
    private var pairing: PairInfo? = null
    private val queue = ArrayDeque<String>()
    @Volatile private var online = false
    private var lastBattery = -100
    private var lastPlugged: Boolean? = null
    private var dndApplied = false
    private var dndBefore = NotificationManager.INTERRUPTION_FILTER_ALL
    private var lastFocus = false
    private var stopping = false

    private val reconnect = Runnable { connect() }

    // ---- lifecycle ------------------------------------------------------------------------

    override fun onCreate() {
        super.onCreate()
        instance = this
        Link.init(this)
        startInForeground("Connecting to Momo…")
        val cm = getSystemService(ConnectivityManager::class.java)
        cm.registerDefaultNetworkCallback(netCallback)
        registerReceiver(batteryReceiver, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        watchCalls(true)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        super.onStartCommand(intent, flags, startId)
        when (intent?.action) {
            ACTION_PAIR -> {
                val info = intent.getStringExtra(EXTRA_TEXT)?.let { Link.parsePairUri(it) }
                if (info != null) {
                    pairing = info
                    Link.rememberPc(info)
                    Link.setConn(Conn.Pairing, info.name)
                    restart()
                }
            }
            ACTION_SEND -> intent.getStringExtra(EXTRA_TEXT)?.let { sendOrQueue(it) }
            ACTION_PREFS -> {
                sendOrQueue(msg("prefs", "alerts" to Link.alerts))
                watchCalls(true)
                if (!Link.dndFocus) restoreDnd()
                lastBattery = -100
                sendBattery(registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED)))
            }
            ACTION_STOP -> {
                stopping = true
                stopSelf()
                return START_NOT_STICKY
            }
        }
        if (!Link.paired && pairing == null) {
            stopSelf()
            return START_NOT_STICKY
        }
        if (ws == null && !main.hasCallbacks(reconnect)) connect()
        return START_STICKY
    }

    override fun onDestroy() {
        instance = null
        stopping = true
        main.removeCallbacksAndMessages(null)
        ws?.close(1000, "bye")
        ws = null
        restoreDnd()
        runCatching { getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(netCallback) }
        runCatching { unregisterReceiver(batteryReceiver) }
        watchCalls(false)
        if (Link.paired) Link.setConn(Conn.Offline)
        super.onDestroy()
    }

    private fun startInForeground(text: String) {
        val type = if (Build.VERSION.SDK_INT >= 34) ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE else 0
        ServiceCompat.startForeground(this, ONGOING_ID, ongoing(text), type)
    }

    private fun ongoing(text: String): Notification {
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        return NotificationCompat.Builder(this, MomoLinkApp.CH_LINK)
            .setSmallIcon(R.drawable.ic_stat_momo)
            .setContentTitle("Momo Link")
            .setContentText(text)
            .setContentIntent(open)
            .addAction(0, "Send clipboard", Clip.sendIntent(this))
            .setOngoing(true)
            .setSilent(true)
            .setPriority(NotificationCompat.PRIORITY_MIN)
            .build()
    }

    private fun updateOngoing(text: String) {
        getSystemService(NotificationManager::class.java).notify(ONGOING_ID, ongoing(text))
    }

    // ---- connection -----------------------------------------------------------------------

    private fun pinnedClient(fingerprint: String): OkHttpClient {
        val trust = object : X509TrustManager {
            override fun checkClientTrusted(chain: Array<X509Certificate>, authType: String) =
                throw CertificateException("not used")

            override fun checkServerTrusted(chain: Array<X509Certificate>, authType: String) {
                val leaf = chain.firstOrNull() ?: throw CertificateException("no certificate")
                val got = MessageDigest.getInstance("SHA-256").digest(leaf.encoded)
                    .joinToString("") { "%02x".format(it) }
                if (got != fingerprint) throw CertificateException("This isn't the Momo you paired with")
            }

            override fun getAcceptedIssuers(): Array<X509Certificate> = arrayOf()
        }
        val tls = SSLContext.getInstance("TLSv1.3").apply { init(null, arrayOf(trust), null) }
        return OkHttpClient.Builder()
            .sslSocketFactory(tls.socketFactory, trust)
            // The certificate is pinned above; the address is a plain IP.
            .hostnameVerifier { _, _ -> true }
            .connectTimeout(5, TimeUnit.SECONDS)
            .readTimeout(0, TimeUnit.MILLISECONDS)
            .pingInterval(45, TimeUnit.SECONDS)
            .build()
    }

    private fun restart() {
        ws?.cancel()
        ws = null
        online = false
        hostIndex = 0
        backoffMs = 1000
        main.removeCallbacks(reconnect)
        connect()
    }

    private fun connect() {
        if (stopping || ws != null) return
        val pair = pairing
        val hosts = pair?.hosts ?: Link.hosts
        val fp = pair?.fingerprint ?: Link.fingerprint
        val port = pair?.port ?: Link.port
        if (hosts.isEmpty() || fp.isEmpty()) return
        if (client == null || pair != null) client = pinnedClient(fp)
        val host = hosts[hostIndex % hosts.size]
        if (!online) Link.setConn(if (pair != null) Conn.Pairing else Conn.Connecting)
        val request = Request.Builder().url("https://$host:$port/").build()
        ws = client!!.newWebSocket(request, Listener(host))
    }

    private inner class Listener(val host: String) : WebSocketListener() {
        override fun onOpen(webSocket: WebSocket, response: Response) = main.post {
            if (webSocket != ws) return@post
            val pair = pairing
            val name = Settings.Global.getString(contentResolver, Settings.Global.DEVICE_NAME) ?: Build.MODEL
            val kind = if (resources.configuration.smallestScreenWidthDp >= 600) "tablet" else "phone"
            if (pair != null) {
                webSocket.send(msg("pair", "code" to pair.code, "name" to name, "kind" to kind))
            } else {
                webSocket.send(msg("hello", "token" to Link.token, "name" to name))
            }
        }.let {}

        override fun onMessage(webSocket: WebSocket, text: String) = main.post {
            if (webSocket == ws) handle(webSocket, host, text)
        }.let {}

        override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) = main.post {
            if (webSocket != ws) return@post
            val pinned = t is javax.net.ssl.SSLHandshakeException && t.message.orEmpty().contains("Momo")
            dropped(if (pinned) "This PC's certificate changed. Pair again." else null)
        }.let {}

        // Momo closed (quit, Link switched off): answer and reconnect at once.
        override fun onClosing(webSocket: WebSocket, code: Int, reason: String) = main.post {
            webSocket.close(1000, null)
            if (webSocket == ws) dropped(null)
        }.let {}

        override fun onClosed(webSocket: WebSocket, code: Int, reason: String) = main.post {
            if (webSocket == ws) dropped(null)
        }.let {}
    }

    private fun dropped(problem: String?) {
        ws = null
        val wasOnline = online
        online = false
        restoreDnd()
        if (stopping) return
        if (problem != null) Link.say(problem)
        if (pairing != null && !wasOnline) {
            // Try each address once while pairing, then give up.
            hostIndex++
            if (hostIndex >= pairing!!.hosts.size) {
                pairing = null
                Link.setConn(if (Link.paired) Conn.Offline else Conn.Unpaired)
                Link.say("Couldn't reach the PC. Same Wi-Fi (or Tailscale) and Momo Link switched on?")
                if (!Link.paired) stopSelf()
                return
            }
            main.postDelayed(reconnect, 300)
            return
        }
        Link.setConn(Conn.Offline)
        updateOngoing("Waiting for ${Link.pcName.ifEmpty { "your PC" }}…")
        hostIndex++
        val cycled = hostIndex % Link.hosts.size.coerceAtLeast(1) == 0
        val delay = if (wasOnline || !cycled) 500L else backoffMs.also { backoffMs = (backoffMs * 2).coerceAtMost(60_000) }
        main.removeCallbacks(reconnect)
        main.postDelayed(reconnect, delay)
    }

    private fun handle(socket: WebSocket, host: String, text: String) {
        val o = runCatching { JSONObject(text) }.getOrNull() ?: return
        when (o.optString("type")) {
            "paired" -> {
                Link.savePaired(o.optString("token"), o.optString("deviceId"), o.optString("pc"))
                pairing = null
                goneOnline(socket, host, o.optString("pc"))
                Link.say("Paired with ${o.optString("pc")} ♡")
            }
            "welcome" -> goneOnline(socket, host, o.optString("pc"))
            "error" -> when (o.optString("reason")) {
                "unknown-device" -> {
                    // The PC removed this device.
                    stopping = true
                    socket.cancel()
                    ws = null
                    Link.forget()
                    Link.say("This device was removed on the PC. Pair again to reconnect.")
                    stopSelf()
                }
                "bad-code" -> {
                    pairing = null
                    socket.cancel()
                    ws = null
                    Link.setConn(if (Link.paired) Conn.Offline else Conn.Unpaired)
                    Link.say("That code expired or was already used. Make a new one on the PC.")
                    if (!Link.paired) stopSelf()
                }
            }
            "state" -> {
                Link.setState(o)
                val focus = o.optBoolean("focus")
                if (focus != lastFocus) {
                    lastFocus = focus
                    if (focus) applyDnd() else restoreDnd()
                }
                MomoWidgetReceiver.updateAll(this)
            }
            "alert" -> Alerts.show(
                this, o.optString("title"), o.optString("body"),
                o.optString("taskId").takeIf { it.isNotEmpty() && it != "null" },
            )
            "prefs" -> Link.alerts = o.optString("alerts", Link.alerts)
            "clip" -> Clip.receive(this, o.optString("text"))
            "reply" -> {
                val key = o.optString("key")
                val (ok, to, why) = NotifListener.reply(this, key, o.optString("text"))
                ws?.send(msg("replied", "key" to key, "ok" to ok, "to" to to, "message" to why))
            }
            "result" -> Link.say(o.optString("message"))
        }
    }

    private fun goneOnline(socket: WebSocket, host: String, pc: String) {
        online = true
        backoffMs = 1000
        hostIndex = 0
        Link.moveHostFirst(host)
        Link.setConn(Conn.Online, pc)
        updateOngoing("Connected to $pc")
        MomoWidgetReceiver.updateAll(this)
        while (queue.isNotEmpty()) socket.send(queue.removeFirst())
        lastBattery = -100
        sendBattery(registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED)))
    }

    private fun sendOrQueue(text: String) {
        val socket = ws
        if (online && socket != null && socket.send(text)) return
        if (queue.size < 50) queue.addLast(text)
        if (socket == null && Link.paired) {
            main.removeCallbacks(reconnect)
            connect()
        }
    }

    private val netCallback = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
            main.post {
                if (!online) {
                    ws?.cancel()
                    ws = null
                    hostIndex = 0
                    backoffMs = 1000
                    main.removeCallbacks(reconnect)
                    main.postDelayed(reconnect, 400)
                }
            }
        }

        override fun onLost(network: Network) {
            main.post { if (online) ws?.cancel() }
        }
    }

    // ---- phone → PC -----------------------------------------------------------------------

    private val batteryReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = sendBattery(intent)
    }

    private fun sendBattery(intent: Intent?) {
        if (intent == null || !online || !Link.sendBattery) return
        val level = intent.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
        val scale = intent.getIntExtra(BatteryManager.EXTRA_SCALE, 100)
        if (level < 0 || scale <= 0) return
        val pct = level * 100 / scale
        val plugged = intent.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0
        val crossed = (lastBattery > 20 && pct <= 20) || (lastBattery > 10 && pct <= 10)
        if (kotlin.math.abs(pct - lastBattery) < 5 && plugged == lastPlugged && !crossed) return
        lastBattery = pct
        lastPlugged = plugged
        ws?.send(msg("battery", "pct" to pct, "charging" to plugged))
    }

    private var callCallback: Any? = null

    @SuppressLint("MissingPermission")
    private fun watchCalls(on: Boolean) {
        val tm = getSystemService(TelephonyManager::class.java) ?: return
        val want = on && Link.sendCalls &&
            packageManager.hasSystemFeature(PackageManager.FEATURE_TELEPHONY) &&
            checkSelfPermission(Manifest.permission.READ_PHONE_STATE) == PackageManager.PERMISSION_GRANTED
        val current = callCallback
        if (want && current == null) {
            if (Build.VERSION.SDK_INT >= 31) {
                val cb = object : TelephonyCallback(), TelephonyCallback.CallStateListener {
                    override fun onCallStateChanged(state: Int) = onCallState(state)
                }
                tm.registerTelephonyCallback(mainExecutor, cb)
                callCallback = cb
            } else {
                @Suppress("DEPRECATION")
                val l = object : PhoneStateListener() {
                    @Deprecated("Deprecated in Java")
                    override fun onCallStateChanged(state: Int, phoneNumber: String?) = onCallState(state)
                }
                @Suppress("DEPRECATION")
                tm.listen(l, PhoneStateListener.LISTEN_CALL_STATE)
                callCallback = l
            }
        } else if (!want && current != null) {
            if (Build.VERSION.SDK_INT >= 31 && current is TelephonyCallback) {
                tm.unregisterTelephonyCallback(current)
            } else {
                @Suppress("DEPRECATION")
                tm.listen(current as PhoneStateListener, PhoneStateListener.LISTEN_NONE)
            }
            callCallback = null
        }
    }

    private fun onCallState(state: Int) {
        if (state == TelephonyManager.CALL_STATE_RINGING && Link.sendCalls) {
            sendOrQueue(msg("call", "state" to "ringing"))
        }
    }

    // ---- Do Not Disturb while Momo's focus timer runs ---------------------------------------

    private fun applyDnd() {
        val nm = getSystemService(NotificationManager::class.java)
        if (!Link.dndFocus || dndApplied || !nm.isNotificationPolicyAccessGranted) return
        dndBefore = nm.currentInterruptionFilter
        if (dndBefore != NotificationManager.INTERRUPTION_FILTER_ALL) return // already quiet
        nm.setInterruptionFilter(NotificationManager.INTERRUPTION_FILTER_PRIORITY)
        dndApplied = true
    }

    private fun restoreDnd() {
        if (!dndApplied) return
        val nm = getSystemService(NotificationManager::class.java)
        if (nm.isNotificationPolicyAccessGranted) nm.setInterruptionFilter(dndBefore)
        dndApplied = false
        lastFocus = false
    }
}
