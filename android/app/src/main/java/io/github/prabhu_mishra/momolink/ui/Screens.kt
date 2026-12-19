package io.github.prabhu_mishra.momolink.ui

import android.Manifest
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.PowerManager
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import io.github.prabhu_mishra.momolink.Conn
import io.github.prabhu_mishra.momolink.Link
import io.github.prabhu_mishra.momolink.LinkService
import io.github.prabhu_mishra.momolink.LinkUi
import io.github.prabhu_mishra.momolink.MomoState
import io.github.prabhu_mishra.momolink.R
import io.github.prabhu_mishra.momolink.TaskItem
import io.github.prabhu_mishra.momolink.focusLabel
import io.github.prabhu_mishra.momolink.formatMs
import io.github.prabhu_mishra.momolink.msg
import kotlinx.coroutines.delay

// ---- theme: Momo's own palette -------------------------------------------------------------

private val Rose = Color(0xFFE3938F)
private val RoseDeep = Color(0xFFB8625E)
private val Cocoa = Color(0xFF4B3431)
private val CocoaSoft = Color(0xFF7D625C)
private val Cream = Color(0xFFFFF6F1)
private val Blush = Color(0xFFFBEAE4)
private val Night = Color(0xFF221B32)
private val Night2 = Color(0xFF2F2645)
private val Lavender = Color(0xFFBDB3E6)

private val Light: ColorScheme = lightColorScheme(
    primary = RoseDeep, onPrimary = Color.White, primaryContainer = Color(0xFFF6D3CC), onPrimaryContainer = Cocoa,
    secondaryContainer = Color(0xFFF2D9CD), onSecondaryContainer = Cocoa,
    background = Cream, onBackground = Cocoa, surface = Cream, onSurface = Cocoa,
    surfaceVariant = Blush, onSurfaceVariant = CocoaSoft, surfaceContainer = Color.White,
    surfaceContainerHigh = Blush, outline = Color(0xFFD9AA99), outlineVariant = Color(0xFFEFD9CF),
    error = Color(0xFFB3261E),
)
private val Dark: ColorScheme = darkColorScheme(
    primary = Rose, onPrimary = Color(0xFF2A1716), primaryContainer = Color(0xFF5A3A45), onPrimaryContainer = Cream,
    secondaryContainer = Night2, onSecondaryContainer = Cream,
    background = Night, onBackground = Cream, surface = Night, onSurface = Cream,
    surfaceVariant = Night2, onSurfaceVariant = Color(0xFFCFC2DA), surfaceContainer = Night2,
    surfaceContainerHigh = Color(0xFF3A3150), outline = Lavender, outlineVariant = Color(0xFF3A3150),
)

@Composable
fun MomoTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = if (isSystemInDarkTheme()) Dark else Light, content = content)
}

private fun moodArt(mood: String) = when (mood) {
    "happy" -> R.drawable.momo_happy
    "pout" -> R.drawable.momo_pout
    "sleepy" -> R.drawable.momo_sleepy
    else -> R.drawable.momo_idle
}

// ---- app ------------------------------------------------------------------------------------

@Composable
fun MomoApp(onPair: (String) -> Unit) {
    val ui by Link.ui.collectAsStateWithLifecycle()
    var settings by remember { mutableStateOf(false) }
    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(ui.messageId) { ui.message?.let { snackbar.showSnackbar(it) } }

    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Box(Modifier.safeDrawingPadding()) {
            when {
                !Link.paired && ui.conn != Conn.Online -> PairScreen(ui, onPair)
                settings -> SettingsScreen(ui, onBack = { settings = false })
                else -> HomeScreen(ui, onSettings = { settings = true })
            }
            SnackbarHost(snackbar, Modifier.align(Alignment.BottomCenter))
        }
    }
}

// ---- pairing --------------------------------------------------------------------------------

@Composable
fun PairScreen(ui: LinkUi, onPair: (String) -> Unit) {
    val scan = rememberLauncherForActivityResult(ScanContract()) { r -> r.contents?.let(onPair) }
    var pasted by remember { mutableStateOf("") }
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(28.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Image(painterResource(R.drawable.momo_happy), null, Modifier.height(240.dp), contentScale = ContentScale.Fit)
        Spacer(Modifier.height(16.dp))
        Text("Take Momo with you", style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.Bold)
        Spacer(Modifier.height(8.dp))
        Text(
            "On your PC, open Momo Settings → Devices and press “Add device”, or run momo link pair. Then scan the code.",
            style = MaterialTheme.typography.bodyLarge,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.widthIn(max = 460.dp),
        )
        Spacer(Modifier.height(24.dp))
        if (ui.conn == Conn.Pairing) {
            Text("Pairing with ${ui.pc.ifEmpty { "your PC" }}…", color = MaterialTheme.colorScheme.primary, fontWeight = FontWeight.SemiBold)
        } else {
            Button(
                onClick = {
                    scan.launch(
                        ScanOptions().setDesiredBarcodeFormats(ScanOptions.QR_CODE)
                            .setPrompt("Scan the code in Momo Settings → Devices")
                            .setBeepEnabled(false).setOrientationLocked(false),
                    )
                },
                contentPadding = PaddingValues(horizontal = 28.dp, vertical = 14.dp),
            ) { Text("Pair with a PC", fontSize = 17.sp) }
            Spacer(Modifier.height(20.dp))
            Row(Modifier.widthIn(max = 460.dp), verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(
                    value = pasted,
                    onValueChange = { pasted = it },
                    label = { Text("…or paste the momo://pair link") },
                    singleLine = true,
                    modifier = Modifier.weight(1f),
                )
                IconButton(onClick = { onPair(pasted) }, enabled = pasted.isNotBlank()) {
                    Icon(Icons.AutoMirrored.Filled.Send, "Pair")
                }
            }
        }
    }
}

// ---- home -----------------------------------------------------------------------------------

@Composable
fun HomeScreen(ui: LinkUi, onSettings: () -> Unit) {
    val wide = LocalConfiguration.current.screenWidthDp >= 600
    val state = ui.state
    Column(Modifier.fillMaxSize()) {
        TopBar(ui, onSettings)
        if (state == null) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("Waiting for Momo…", color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            return@Column
        }
        if (wide) {
            Row(Modifier.fillMaxSize().padding(horizontal = 24.dp), horizontalArrangement = Arrangement.spacedBy(28.dp)) {
                Column(
                    Modifier.weight(0.42f).verticalScroll(rememberScrollState()).padding(bottom = 24.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Image(
                        painterResource(moodArt(state.mood)), "Momo",
                        Modifier.height(300.dp).padding(vertical = 8.dp), contentScale = ContentScale.Fit,
                    )
                    TimerCard(state)
                    Spacer(Modifier.height(14.dp))
                    StatsLine(state)
                }
                TaskPane(state, Modifier.weight(0.58f))
            }
        } else {
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 18.dp, end = 18.dp, bottom = 90.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                item { TimerCard(state, showMomo = true) }
                item { StatsLine(state) }
                item { QuickAdd() }
                taskItems(state)
            }
        }
    }
}

@Composable
private fun TopBar(ui: LinkUi, onSettings: () -> Unit) {
    val dot = when (ui.conn) {
        Conn.Online -> Color(0xFF6BBF7A)
        Conn.Connecting, Conn.Pairing -> Color(0xFFE5B55C)
        else -> MaterialTheme.colorScheme.outline
    }
    val text = when (ui.conn) {
        Conn.Online -> "With you on ${ui.pc}"
        Conn.Connecting, Conn.Pairing -> "Connecting to ${ui.pc.ifEmpty { "your PC" }}…"
        else -> "${ui.pc.ifEmpty { "PC" }} is out of reach · showing the last update"
    }
    Row(Modifier.fillMaxWidth().padding(start = 18.dp, end = 6.dp, top = 10.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Image(
            painterResource(R.drawable.momo_face), null,
            Modifier.size(46.dp).clip(CircleShape).background(MaterialTheme.colorScheme.surfaceContainerHigh),
        )
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text("Momo", style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(8.dp).clip(CircleShape).background(dot))
                Spacer(Modifier.width(6.dp))
                Text(text, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
        IconButton(onClick = onSettings) { Icon(Icons.Filled.Settings, "Settings") }
    }
}

@Composable
private fun TimerCard(state: MomoState, showMomo: Boolean = false) {
    val context = LocalContext.current
    val timer = state.timer
    var now by remember { mutableLongStateOf(android.os.SystemClock.elapsedRealtime()) }
    LaunchedEffect(timer) {
        while (timer?.running == true) {
            now = android.os.SystemClock.elapsedRealtime()
            delay(250)
        }
    }
    Card(
        Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(24.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
    ) {
        Row(verticalAlignment = Alignment.Bottom) {
        Column(Modifier.padding(20.dp).weight(1f)) {
            Text(
                when {
                    timer == null -> "No timer running"
                    timer.paused -> "${timer.label} · paused"
                    else -> timer.label
                },
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                if (timer == null) "00:00" else formatMs(timer.msNow(now)),
                fontSize = 54.sp,
                color = if (timer == null || timer.paused) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
                fontWeight = FontWeight.Bold,
                style = MaterialTheme.typography.displayMedium.copy(fontFeatureSettings = "tnum"),
            )
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Button(onClick = { LinkService.send(context, msg("timer", "action" to "toggle")) }) {
                    Text(
                        when {
                            timer == null -> "Start"
                            timer.running -> "Pause"
                            else -> "Resume"
                        },
                    )
                }
                if (timer == null || timer.kind != "focus") {
                    FilledTonalButton(onClick = { LinkService.send(context, msg("timer", "action" to "focus")) }) {
                        Text("🍅 Focus")
                    }
                }
            }
        }
        if (showMomo) {
            Image(
                painterResource(moodArt(state.mood)), "Momo",
                Modifier.height(150.dp).padding(end = 12.dp, top = 8.dp), contentScale = ContentScale.Fit,
            )
        }
        }
    }
}

@Composable
private fun StatsLine(state: MomoState) {
    val streak = if (state.streak > 0) " · 🔥 ${state.streak}-day streak" else ""
    Text(
        "${state.doneToday} done today · ${focusLabel(state.focusMin)} focus$streak",
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(horizontal = 4.dp),
    )
}

@Composable
private fun QuickAdd() {
    val context = LocalContext.current
    var text by remember { mutableStateOf("") }
    fun submit() {
        if (text.isBlank()) return
        LinkService.send(context, msg("add_task", "text" to text.trim()))
        text = ""
    }
    OutlinedTextField(
        value = text,
        onValueChange = { text = it },
        placeholder = { Text("Add a task… e.g. Gym kal 7pm !") },
        singleLine = true,
        shape = RoundedCornerShape(18.dp),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
        keyboardActions = KeyboardActions(onSend = { submit() }),
        trailingIcon = {
            IconButton(onClick = { submit() }, enabled = text.isNotBlank()) {
                Icon(Icons.AutoMirrored.Filled.Send, "Add")
            }
        },
        modifier = Modifier.fillMaxWidth(),
    )
}

@Composable
private fun TaskPane(state: MomoState, modifier: Modifier) {
    LazyColumn(
        modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = 90.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        item { QuickAdd() }
        taskItems(state)
    }
}

private fun androidx.compose.foundation.lazy.LazyListScope.taskItems(state: MomoState) {
    item {
        Text(
            if (state.today.isEmpty()) "Nothing left for today ♡" else "Today",
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.Bold,
            modifier = Modifier.padding(top = 10.dp, start = 4.dp),
        )
    }
    items(state.today, key = { it.id }) { TaskRow(it) }
    if (state.upcoming.isNotEmpty()) {
        item {
            Text("Next", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold, modifier = Modifier.padding(top = 12.dp, start = 4.dp))
        }
        items(state.upcoming, key = { "n" + it.id }) { n ->
            Row(Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 4.dp)) {
                Text(n.title, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(n.whenLabel, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

@Composable
private fun TaskRow(task: TaskItem) {
    val context = LocalContext.current
    Card(
        Modifier.fillMaxWidth().clickable {
            Link.markDone(task.id)
            LinkService.send(context, msg("toggle_task", "id" to task.id))
        },
        shape = RoundedCornerShape(18.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
    ) {
        Row(Modifier.padding(horizontal = 16.dp, vertical = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier.size(22.dp).clip(CircleShape)
                    .border(2.dp, if (task.high) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline, CircleShape),
            )
            Spacer(Modifier.width(14.dp))
            Text(task.title, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(
                if (task.overdue) "overdue" else task.time,
                style = MaterialTheme.typography.bodySmall,
                color = if (task.overdue) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

// ---- settings -------------------------------------------------------------------------------

@Composable
fun SettingsScreen(ui: LinkUi, onBack: () -> Unit) {
    val context = LocalContext.current
    var alerts by remember { mutableStateOf(Link.alerts) }
    var battery by remember { mutableStateOf(Link.sendBattery) }
    var calls by remember { mutableStateOf(Link.sendCalls) }
    var dnd by remember { mutableStateOf(Link.dndFocus) }
    var tick by remember { mutableStateOf(0) } // re-read system permissions after returning
    val hasPhone = context.packageManager.hasSystemFeature(PackageManager.FEATURE_TELEPHONY)
    val phonePerm = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        calls = ok
        Link.sendCalls = ok
        LinkService.start(context, LinkService.ACTION_PREFS)
    }
    fun prefsChanged() = LinkService.start(context, LinkService.ACTION_PREFS)
    LaunchedEffect(ui.conn) { alerts = Link.alerts }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Row(Modifier.padding(6.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back") }
            Text("Settings", style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
        }
        Column(Modifier.padding(horizontal = 20.dp).widthIn(max = 640.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
            Section("Momo's reminders on this device") {
                Text(
                    "Task reminders, finished timers and breaks from your PC.",
                    style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                val modes = listOf("off" to "Off", "away" to "When I'm away", "always" to "Always")
                SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                    modes.forEachIndexed { i, (key, label) ->
                        SegmentedButton(
                            selected = alerts == key,
                            onClick = {
                                alerts = key
                                Link.alerts = key
                                prefsChanged()
                            },
                            shape = SegmentedButtonDefaults.itemShape(i, modes.size),
                        ) { Text(label, maxLines = 1) }
                    }
                }
                Text(
                    "“When I'm away” means after 5 minutes without using the PC.",
                    style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Section("Tell Momo on the PC") {
                ToggleRow("My battery", "Momo warns you on the PC at 20% and 10%", battery) {
                    battery = it; Link.sendBattery = it; prefsChanged()
                }
                if (hasPhone) {
                    ToggleRow("Incoming calls", "Momo says when your phone rings (no number or name)", calls) { on ->
                        if (on && context.checkSelfPermission(Manifest.permission.READ_PHONE_STATE) != PackageManager.PERMISSION_GRANTED) {
                            phonePerm.launch(Manifest.permission.READ_PHONE_STATE)
                        } else {
                            calls = on; Link.sendCalls = on; prefsChanged()
                        }
                    }
                }
            }
            Section("Focus") {
                val nm = context.getSystemService(NotificationManager::class.java)
                val granted = remember(tick) { nm.isNotificationPolicyAccessGranted }
                ToggleRow("Do Not Disturb during focus", "While Momo's 🍅 focus timer runs, this device goes quiet", dnd && granted) { on ->
                    if (on && !granted) {
                        context.startActivity(Intent(Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS))
                        tick++
                    }
                    dnd = on; Link.dndFocus = on; prefsChanged()
                }
                if (dnd && !granted) {
                    Text("Allow Momo Link under “Do Not Disturb access”, then come back.", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                }
            }
            Section("Stay connected") {
                val pm = context.getSystemService(PowerManager::class.java)
                val ignoring = remember(tick) { pm.isIgnoringBatteryOptimizations(context.packageName) }
                Text(
                    if (ignoring) "Momo Link may run in the background. ✓"
                    else "Android may pause Momo Link to save battery, so reminders arrive late. Let it run in the background:",
                    style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                if (!ignoring) {
                    OutlinedButton(onClick = {
                        context.startActivity(
                            Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:${context.packageName}")),
                        )
                        tick++
                    }) { Text("Allow background use") }
                }
            }
            Section("Paired PC") {
                Text(ui.pc.ifEmpty { "Unknown" }, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold)
                Text(Link.hosts.joinToString(" · "), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                TextButton(
                    onClick = {
                        LinkService.start(context, LinkService.ACTION_STOP)
                        Link.forget()
                        onBack()
                    },
                    colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error),
                ) { Text("Unpair this device") }
                Text("Also remove it on the PC under Settings → Devices.", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Spacer(Modifier.height(30.dp))
        }
    }
}

@Composable
private fun Section(title: String, content: @Composable () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
        content()
        HorizontalDivider(Modifier.padding(top = 6.dp), color = MaterialTheme.colorScheme.outlineVariant)
    }
}

@Composable
private fun ToggleRow(title: String, detail: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.Medium)
            Text(detail, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Spacer(Modifier.width(12.dp))
        Switch(checked = checked, onCheckedChange = onChange)
    }
}

/** True when the app may post notifications (Android 13+ asks). */
fun Context.canNotify() = checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
