package io.github.prabhu_mishra.momolink

import android.Manifest
import android.content.Intent
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import io.github.prabhu_mishra.momolink.ui.MomoApp
import io.github.prabhu_mishra.momolink.ui.MomoTheme
import io.github.prabhu_mishra.momolink.ui.canNotify

class MainActivity : ComponentActivity() {
    private val askNotify = registerForActivityResult(ActivityResultContracts.RequestPermission()) {}

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        Link.init(this)
        setContent { MomoTheme { MomoApp(onPair = ::pair) } }
        if (Build.VERSION.SDK_INT >= 33 && !canNotify()) askNotify.launch(Manifest.permission.POST_NOTIFICATIONS)
        if (!handle(intent) && Link.paired) LinkService.start(this)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handle(intent)
    }

    /** A momo://pair link (from the QR, a paste, or `adb shell am start -d`). */
    private fun handle(intent: Intent?): Boolean {
        val uri = intent?.data?.toString() ?: return false
        pair(uri)
        return true
    }

    private fun pair(text: String) {
        if (Link.parsePairUri(text) == null) {
            Link.say("That isn't a Momo pairing code.")
            return
        }
        LinkService.start(this, LinkService.ACTION_PAIR, text)
    }
}
