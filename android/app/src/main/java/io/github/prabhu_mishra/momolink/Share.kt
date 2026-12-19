package io.github.prabhu_mishra.momolink

import android.app.Activity
import android.app.Notification
import android.app.NotificationManager
import android.app.RemoteInput
import android.app.PendingIntent
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import android.service.quicksettings.TileService
import android.widget.Toast
import androidx.core.app.NotificationManagerCompat

// ---- phone notifications → PC -------------------------------------------------------------

/**
 * Mirrors notifications from the apps the user picked to Momo on the PC, and
 * tells the PC when they go away. Nothing is sent while not connected.
 */
class NotifListener : NotificationListenerService() {
    /** What was last sent per notification, so updates that change nothing are skipped. */
    private val sent = HashMap<String, Int>()

    override fun onNotificationPosted(sbn: StatusBarNotification) {
        Link.init(this)
        if (!Link.notifEnabled || sbn.packageName == packageName) return
        val n = sbn.notification
        if (sbn.isOngoing || n.flags and Notification.FLAG_GROUP_SUMMARY != 0) return
        if (Link.notifAll) {
            // All apps: leave out the noise (system, silent, progress, media).
            if (sbn.packageName in QUIET_PACKAGES) return
            if (n.category in QUIET_CATEGORIES) return
            if (n.flags and Notification.FLAG_LOCAL_ONLY != 0) return
            val r = Ranking()
            if (currentRanking?.getRanking(sbn.key, r) == true && r.importance < NotificationManager.IMPORTANCE_DEFAULT) return
        } else if (sbn.packageName !in Link.notifApps) {
            return
        }
        val e = n.extras
        val title = (e.getCharSequence(Notification.EXTRA_TITLE) ?: "").toString().trim()
        val text = (e.getCharSequence(Notification.EXTRA_BIG_TEXT) ?: e.getCharSequence(Notification.EXTRA_TEXT) ?: "")
            .toString().trim()
        if (title.isEmpty() && text.isEmpty()) return
        val replyAction = n.actions?.firstOrNull { a -> a.remoteInputs?.any { it.allowFreeFormInput } == true }
        if (replyAction != null) {
            replies[sbn.key] = Reply(replyAction, title.ifEmpty { "them" })
            while (replies.size > 100) replies.remove(replies.keys.first())
        }
        val hash = (title + "\u0000" + text).hashCode()
        if (sent[sbn.key] == hash) return
        val app = runCatching {
            packageManager.getApplicationLabel(packageManager.getApplicationInfo(sbn.packageName, 0)).toString()
        }.getOrDefault(sbn.packageName)
        val delivered = LinkService.sendIfOnline(
            msg("notif", "key" to sbn.key, "app" to sbn.packageName, "appName" to app, "title" to title, "text" to text.take(1000), "reply" to (replyAction != null)),
        )
        if (delivered) {
            sent[sbn.key] = hash
            if (sent.size > 200) sent.remove(sent.keys.first())
        }
    }

    override fun onNotificationRemoved(sbn: StatusBarNotification) {
        replies.remove(sbn.key)
        if (sent.remove(sbn.key) != null) LinkService.sendIfOnline(msg("notif_removed", "key" to sbn.key))
    }

    private class Reply(val action: Notification.Action, val to: String)

    companion object {
        private val QUIET_PACKAGES = setOf("android", "com.android.systemui", "com.android.providers.downloads")
        private val QUIET_CATEGORIES = setOf(
            Notification.CATEGORY_PROGRESS, Notification.CATEGORY_SERVICE, Notification.CATEGORY_TRANSPORT,
            Notification.CATEGORY_SYSTEM, Notification.CATEGORY_STATUS, Notification.CATEGORY_NAVIGATION,
        )
        private val replies = java.util.Collections.synchronizedMap(LinkedHashMap<String, Reply>())

        /**
         * Answers a notification with [text] the way its own reply box would
         * (WhatsApp, Telegram, Messages…). Returns (ok, who, why-not).
         */
        fun reply(context: Context, key: String, text: String): Triple<Boolean, String, String> {
            val r = replies[key] ?: return Triple(false, "them", "That chat can't be answered anymore.")
            return try {
                val inputs = r.action.remoteInputs
                val results = Bundle().apply { inputs.forEach { putCharSequence(it.resultKey, text) } }
                val intent = Intent()
                RemoteInput.addResultsToIntent(inputs, intent, results)
                r.action.actionIntent.send(context, 0, intent)
                replies.remove(key)
                Triple(true, r.to, "")
            } catch (e: Exception) {
                Triple(false, r.to, "The phone couldn't send it.")
            }
        }

        fun hasAccess(context: Context) =
            context.packageName in NotificationManagerCompat.getEnabledListenerPackages(context)
    }
}

// ---- clipboard ------------------------------------------------------------------------------

object Clip {
    /** The text last moved either way, so the same copy doesn't bounce back. */
    @Volatile var last: String? = null

    /** Text from the PC: straight onto this device's clipboard. */
    fun receive(context: Context, text: String) {
        if (!Link.clipReceive || text == last) return
        last = text
        val cm = context.getSystemService(ClipboardManager::class.java)
        cm.setPrimaryClip(ClipData.newPlainText("Momo", text))
    }

    fun send(context: Context, text: String?): Boolean {
        val t = text?.takeIf { it.isNotBlank() } ?: return false
        if (t.toByteArray().size > 48 * 1024) {
            Toast.makeText(context, "That's too long to send", Toast.LENGTH_SHORT).show()
            return false
        }
        last = t
        LinkService.send(context, msg("clip", "text" to t))
        val pc = Link.pcName.ifEmpty { "your PC" }
        Toast.makeText(context, "Sent to $pc ♡", Toast.LENGTH_SHORT).show()
        return true
    }

    fun sendIntent(context: Context): PendingIntent = PendingIntent.getActivity(
        context, 7,
        Intent(context, ClipSendActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        PendingIntent.FLAG_IMMUTABLE,
    )
}

/**
 * An invisible screen: Android only lets the app in front read the clipboard,
 * so the tile and the notification button open this for a moment. It also
 * takes text from the Share menu.
 */
class ClipSendActivity : Activity() {
    private var done = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Link.init(this)
        if (!Link.paired) {
            Toast.makeText(this, "Pair Momo Link with your PC first", Toast.LENGTH_SHORT).show()
            finish()
            return
        }
        if (intent?.action == Intent.ACTION_SEND) {
            Clip.send(this, intent.getStringExtra(Intent.EXTRA_TEXT))
            done = true
            finish()
        }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!hasFocus || done) return
        done = true
        val cm = getSystemService(ClipboardManager::class.java)
        val text = cm.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(this)?.toString()
        if (!Clip.send(this, text)) Toast.makeText(this, "Nothing to send: the clipboard is empty", Toast.LENGTH_SHORT).show()
        finish()
    }
}

/** Quick Settings tile: "Send clipboard" to the PC. */
class ClipTileService : TileService() {
    override fun onClick() {
        val pi = Clip.sendIntent(this)
        if (Build.VERSION.SDK_INT >= 34) {
            startActivityAndCollapse(pi)
        } else {
            @Suppress("DEPRECATION", "StartActivityAndCollapseDeprecated")
            startActivityAndCollapse(Intent(this, ClipSendActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
    }

    companion object {
        fun component(context: Context) = ComponentName(context, ClipTileService::class.java)
    }
}
