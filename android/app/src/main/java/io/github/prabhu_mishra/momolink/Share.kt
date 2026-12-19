package io.github.prabhu_mishra.momolink

import android.app.Activity
import android.app.Notification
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
        if (!Link.notifEnabled || sbn.packageName == packageName || sbn.packageName !in Link.notifApps) return
        val n = sbn.notification
        if (sbn.isOngoing || n.flags and Notification.FLAG_GROUP_SUMMARY != 0) return
        val e = n.extras
        val title = (e.getCharSequence(Notification.EXTRA_TITLE) ?: "").toString().trim()
        val text = (e.getCharSequence(Notification.EXTRA_BIG_TEXT) ?: e.getCharSequence(Notification.EXTRA_TEXT) ?: "")
            .toString().trim()
        if (title.isEmpty() && text.isEmpty()) return
        val hash = (title + "\u0000" + text).hashCode()
        if (sent[sbn.key] == hash) return
        val app = runCatching {
            packageManager.getApplicationLabel(packageManager.getApplicationInfo(sbn.packageName, 0)).toString()
        }.getOrDefault(sbn.packageName)
        val delivered = LinkService.sendIfOnline(
            msg("notif", "key" to sbn.key, "app" to sbn.packageName, "appName" to app, "title" to title, "text" to text.take(1000)),
        )
        if (delivered) {
            sent[sbn.key] = hash
            if (sent.size > 200) sent.remove(sent.keys.first())
        }
    }

    override fun onNotificationRemoved(sbn: StatusBarNotification) {
        if (sent.remove(sbn.key) != null) LinkService.sendIfOnline(msg("notif_removed", "key" to sbn.key))
    }

    companion object {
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
