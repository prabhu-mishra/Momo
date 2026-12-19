package io.github.prabhu_mishra.momolink.ui

import android.Manifest
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.PowerManager
import android.os.SystemClock
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.Crossfade
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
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
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.core.graphics.drawable.toBitmap
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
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
import io.github.prabhu_mishra.momolink.NotifListener
import io.github.prabhu_mishra.momolink.R
import io.github.prabhu_mishra.momolink.TaskItem
import io.github.prabhu_mishra.momolink.focusLabel
import io.github.prabhu_mishra.momolink.formatMs
import io.github.prabhu_mishra.momolink.msg
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.text.DateFormat
import java.util.Date

// ---- tokens (Claude Design: "Momo Link redesign") ----------------------------------------------

@Immutable
data class MomoColors(
    val bg: Color, val surf: Color, val surfHigh: Color, val chip: Color,
    val text: Color, val soft: Color, val primary: Color, val onPrimary: Color,
    val roseSoft: Color, val line: Color, val track: Color, val avatar: Color, val ring: Color,
    val online: Color, val connecting: Color, val offline: Color,
)

private val CreamTokens = MomoColors(
    bg = Color(0xFFFFF6F1), surf = Color(0xFFFBEAE4), surfHigh = Color(0xFFF6DDD5), chip = Color(0xFFF6D3CC),
    text = Color(0xFF4B3431), soft = Color(0xFF7D625C), primary = Color(0xFFA8504D), onPrimary = Color(0xFFFFF6F1),
    roseSoft = Color(0xFFE3938F), line = Color(0xFFEBD3CB), track = Color(0xFFF1D6CE), avatar = Color(0xFFF8DDD3),
    ring = Color(0xFF7D625C), online = Color(0xFF4E9A6E), connecting = Color(0xFFC98A1E), offline = Color(0xFFA3918C),
)

private val NightTokens = MomoColors(
    bg = Color(0xFF221B32), surf = Color(0xFF2F2645), surfHigh = Color(0xFF3A3054), chip = Color(0xFF4A3D5E),
    text = Color(0xFFFFF6F1), soft = Color(0xFFCFC2DA), primary = Color(0xFFE3938F), onPrimary = Color(0xFF2A1F33),
    roseSoft = Color(0xFFE3938F), line = Color(0xFF3F3559), track = Color(0xFF4A3D5E), avatar = Color(0xFF4A3D5E),
    ring = Color(0xFFBDB3E6), online = Color(0xFF7DD3A0), connecting = Color(0xFFF0C46B), offline = Color(0xFF8F84A6),
)

private val LocalMomo = staticCompositionLocalOf { CreamTokens }
private val M: MomoColors @Composable get() = LocalMomo.current

val Fredoka = FontFamily(
    Font(R.font.fredoka_medium, FontWeight.Medium),
    Font(R.font.fredoka_semibold, FontWeight.SemiBold),
)
val Nunito = FontFamily(
    Font(R.font.nunito_semibold, FontWeight.SemiBold),
    Font(R.font.nunito_bold, FontWeight.Bold),
    Font(R.font.nunito_extrabold, FontWeight.ExtraBold),
)

private fun fredoka(size: Int, line: Int, weight: FontWeight = FontWeight.Medium) =
    TextStyle(fontFamily = Fredoka, fontWeight = weight, fontSize = size.sp, lineHeight = line.sp)

private fun nunito(size: Int, line: Int, weight: FontWeight = FontWeight.SemiBold, tracking: Double = 0.0) =
    TextStyle(fontFamily = Nunito, fontWeight = weight, fontSize = size.sp, lineHeight = line.sp, letterSpacing = tracking.sp)

private object Type {
    val timer = fredoka(60, 62, FontWeight.SemiBold).copy(fontFeatureSettings = "tnum", letterSpacing = (-1).sp)
    val display = fredoka(34, 40, FontWeight.SemiBold)
    val headline = fredoka(24, 30)
    val title = fredoka(18, 24)
    val bodyLarge = nunito(16, 22, FontWeight.Bold)
    val body = nunito(14, 20)
    val label = nunito(12, 16, FontWeight.ExtraBold, 0.2)
    val caption = nunito(11, 14, FontWeight.ExtraBold)
}

private fun scheme(c: MomoColors, dark: Boolean): ColorScheme {
    val base = if (dark) darkColorScheme() else lightColorScheme()
    return base.copy(
        primary = c.primary, onPrimary = c.onPrimary, primaryContainer = c.chip, onPrimaryContainer = c.text,
        secondaryContainer = c.chip, onSecondaryContainer = c.text,
        background = c.bg, onBackground = c.text, surface = c.bg, onSurface = c.text,
        surfaceVariant = c.surf, onSurfaceVariant = c.soft, surfaceContainer = c.surf,
        surfaceContainerHigh = c.surfHigh, surfaceContainerHighest = c.chip,
        outline = c.ring, outlineVariant = c.line, inverseSurface = c.text, inverseOnSurface = c.bg,
    )
}

@Composable
fun MomoTheme(content: @Composable () -> Unit) {
    val mode by Link.themeFlow.collectAsStateWithLifecycle()
    val systemDark = isSystemInDarkTheme()
    val dark = when (mode) {
        "day" -> false
        "night" -> true
        else -> systemDark
    }
    val activity = LocalContext.current as? androidx.activity.ComponentActivity
    androidx.compose.runtime.LaunchedEffect(dark, activity) {
        // Status and navigation bar icons follow the chosen theme too.
        activity?.enableEdgeToEdge(
            if (dark) androidx.activity.SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
            else androidx.activity.SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT),
        )
    }
    val c = if (dark) NightTokens else CreamTokens
    val type = Typography(
        displaySmall = Type.display, headlineSmall = Type.headline, titleLarge = fredoka(20, 24),
        titleMedium = Type.title, bodyLarge = Type.bodyLarge, bodyMedium = Type.body, bodySmall = nunito(13, 17),
        labelLarge = nunito(15, 20, FontWeight.ExtraBold), labelMedium = Type.label, labelSmall = Type.caption,
    )
    CompositionLocalProvider(LocalMomo provides c) {
        MaterialTheme(colorScheme = scheme(c, dark), typography = type, content = content)
    }
}

private val MoodArt = mapOf(
    "idle" to R.drawable.momo_idle, "happy" to R.drawable.momo_happy,
    "pout" to R.drawable.momo_pout, "sleepy" to R.drawable.momo_sleepy,
)

private val MoodLine = mapOf(
    "idle" to "Right here with you ✿",
    "happy" to "You're on a roll ♡",
    "pout" to "Hey… you forgot about me",
    "sleepy" to "Zzz… see you back at the PC",
)

private fun effectiveMood(ui: LinkUi, s: MomoState) =
    if (ui.conn == Conn.Offline || s.away) "sleepy" else s.mood.takeIf { it in MoodArt } ?: "idle"

// ---- app --------------------------------------------------------------------------------------

@Composable
fun MomoApp(onPair: (String) -> Unit) {
    val ui by Link.ui.collectAsStateWithLifecycle()
    var screen by remember { mutableStateOf("home") }
    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(ui.messageId) { ui.message?.let { snackbar.showSnackbar(it) } }

    Surface(Modifier.fillMaxSize(), color = M.bg, contentColor = M.text) {
        Box(Modifier.safeDrawingPadding()) {
            when {
                !Link.paired && ui.conn != Conn.Online -> PairScreen(ui, onPair)
                screen == "apps" -> AppPickerScreen(onBack = { screen = "settings" })
                screen == "settings" -> SettingsScreen(ui, onBack = { screen = "home" }, onApps = { screen = "apps" })
                else -> HomeScreen(ui, onSettings = { screen = "settings" })
            }
            SnackbarHost(snackbar, Modifier.align(Alignment.BottomCenter))
        }
    }
}

// ---- small drawn icons ----------------------------------------------------------------------

@Composable
private fun Flower(size: Dp, hole: Color, color: Color = M.roseSoft) {
    Canvas(Modifier.size(size)) {
        val u = this.size.width / 40f
        listOf(20f to 10f, 29.5f to 16.9f, 25.9f to 28.1f, 14.1f to 28.1f, 10.5f to 16.9f).forEach { (x, y) ->
            drawCircle(color, 7f * u, Offset(x * u, y * u))
        }
        drawCircle(hole, 4.5f * u, Offset(20f * u, 20f * u))
    }
}

@Composable
private fun Tomato(size: Dp, color: Color = M.roseSoft, stem: Color = Color(0xFF6FA27C)) {
    Canvas(Modifier.size(size)) {
        val u = this.size.width / 24f
        drawCircle(color, 8f * u, Offset(12f * u, 14f * u))
        val p = Path().apply { moveTo(12f * u, 6f * u); quadraticTo(12f * u, 3f * u, 15f * u, 3f * u) }
        drawPath(p, stem, style = Stroke(2f * u, cap = StrokeCap.Round))
    }
}

@Composable
private fun PauseGlyph(color: Color) {
    Canvas(Modifier.size(18.dp)) {
        val u = size.width / 24f
        drawRoundRect(color, Offset(6f * u, 5f * u), Size(4f * u, 14f * u), CornerRadius(1.5f * u))
        drawRoundRect(color, Offset(14f * u, 5f * u), Size(4f * u, 14f * u), CornerRadius(1.5f * u))
    }
}

@Composable
private fun PlayGlyph(color: Color) {
    Canvas(Modifier.size(18.dp)) {
        val u = size.width / 24f
        val p = Path().apply { moveTo(8f * u, 5.5f * u); lineTo(19.5f * u, 12f * u); lineTo(8f * u, 18.5f * u); close() }
        drawPath(p, color)
    }
}

@Composable
private fun StopGlyph(color: Color) {
    Canvas(Modifier.size(16.dp)) {
        val u = size.width / 24f
        drawRoundRect(color, Offset(6f * u, 6f * u), Size(12f * u, 12f * u), CornerRadius(3f * u))
    }
}

@Composable
private fun FlameGlyph() {
    val c = M.roseSoft
    Canvas(Modifier.size(14.dp)) {
        val u = size.width / 24f
        val p = Path().apply {
            moveTo(12f * u, 2f * u)
            cubicTo(13f * u, 6f * u, 18f * u, 8f * u, 18f * u, 14f * u)
            cubicTo(18f * u, 17.3f * u, 15.3f * u, 20f * u, 12f * u, 20f * u)
            cubicTo(8.7f * u, 20f * u, 6f * u, 17.3f * u, 6f * u, 14f * u)
            cubicTo(6f * u, 11f * u, 8f * u, 9f * u, 9f * u, 8f * u)
            cubicTo(9f * u, 10f * u, 10f * u, 11f * u, 11f * u, 11f * u)
            cubicTo(11f * u, 7f * u, 10f * u, 5f * u, 12f * u, 2f * u)
            close()
        }
        drawPath(p, c)
    }
}

// ---- pairing --------------------------------------------------------------------------------

@Composable
fun PairScreen(ui: LinkUi, onPair: (String) -> Unit) {
    val scan = rememberLauncherForActivityResult(ScanContract()) { r -> r.contents?.let(onPair) }
    var pasted by remember { mutableStateOf("") }
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Box(Modifier.size(260.dp).clip(CircleShape).background(M.surf), contentAlignment = Alignment.BottomCenter) {
            Image(painterResource(R.drawable.momo_happy), null, Modifier.height(240.dp), contentScale = ContentScale.Fit)
        }
        Spacer(Modifier.height(24.dp))
        Text("Take Momo with you", style = Type.display, color = M.text)
        Spacer(Modifier.height(10.dp))
        Text(
            "On your PC, open Momo Settings → Devices and press “Add device”, or run momo link pair. Then scan the code.",
            style = Type.body.copy(fontSize = 15.sp, lineHeight = 22.sp),
            color = M.soft,
            modifier = Modifier.widthIn(max = 420.dp),
        )
        Spacer(Modifier.height(28.dp))
        if (ui.conn == Conn.Pairing) {
            Row(
                Modifier.clip(RoundedCornerShape(999.dp)).background(M.chip).padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.size(8.dp).clip(CircleShape).background(M.connecting))
                Spacer(Modifier.width(8.dp))
                Text("Pairing with ${ui.pc.ifEmpty { "your PC" }}…", style = Type.label, color = M.text)
            }
        } else {
            PillButton("Pair with a PC", Modifier.widthIn(min = 220.dp)) {
                scan.launch(
                    ScanOptions().setDesiredBarcodeFormats(ScanOptions.QR_CODE)
                        .setPrompt("Scan the code in Momo Settings → Devices")
                        .setBeepEnabled(false).setOrientationLocked(false),
                )
            }
            Spacer(Modifier.height(20.dp))
            InputBar(
                value = pasted,
                onValue = { pasted = it },
                placeholder = "…or paste the momo://pair link",
                leading = false,
                modifier = Modifier.widthIn(max = 420.dp),
                onSubmit = { if (pasted.isNotBlank()) onPair(pasted) },
            )
        }
    }
}

@Composable
private fun PillButton(text: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Button(
        onClick = onClick,
        modifier = modifier.height(52.dp),
        shape = RoundedCornerShape(999.dp),
        colors = ButtonDefaults.buttonColors(containerColor = M.primary, contentColor = M.onPrimary),
        contentPadding = PaddingValues(horizontal = 28.dp),
    ) { Text(text, style = nunito(16, 20, FontWeight.ExtraBold)) }
}

// ---- home -----------------------------------------------------------------------------------

@Composable
fun HomeScreen(ui: LinkUi, onSettings: () -> Unit) {
    val wide = LocalConfiguration.current.screenWidthDp >= 600
    val state = ui.state
    Column(Modifier.fillMaxSize()) {
        Header(ui, onSettings, Modifier.padding(horizontal = 20.dp))
        if (state == null) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("Waiting for Momo…", style = Type.title, color = M.soft)
            }
            return@Column
        }
        val mood = effectiveMood(ui, state)
        if (wide) {
            Row(
                Modifier.fillMaxSize().padding(horizontal = 24.dp),
                horizontalArrangement = Arrangement.spacedBy(32.dp),
            ) {
                Column(
                    Modifier.weight(0.44f).fillMaxHeight().verticalScroll(rememberScrollState()).padding(bottom = 32.dp),
                ) {
                    OfflineChip(ui, state)
                    Text(MoodLine[mood].orEmpty(), style = Type.headline, color = M.text, modifier = Modifier.padding(top = 16.dp, start = 4.dp))
                    MoodImage(mood, Modifier.fillMaxWidth().height(320.dp).padding(vertical = 8.dp))
                    TimerCard(state, momoSpace = 0.dp)
                    Spacer(Modifier.height(12.dp))
                    StatChips(state)
                }
                LazyColumn(
                    Modifier.weight(0.56f).fillMaxHeight(),
                    contentPadding = PaddingValues(top = 12.dp, bottom = 90.dp),
                ) {
                    item { QuickAdd() }
                    taskSections(state)
                }
            }
        } else {
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 20.dp, end = 20.dp, bottom = 90.dp),
            ) {
                item { OfflineChip(ui, state) }
                item { MomoAndTimer(state, mood) }
                item { Spacer(Modifier.height(12.dp)); StatChips(state) }
                item { Spacer(Modifier.height(14.dp)); QuickAdd() }
                taskSections(state)
            }
        }
    }
}

@Composable
private fun Header(ui: LinkUi, onSettings: () -> Unit, modifier: Modifier = Modifier) {
    val (dot, text) = when (ui.conn) {
        Conn.Online -> M.online to "With you on ${ui.pc}"
        Conn.Connecting, Conn.Pairing -> M.connecting to "Connecting to ${ui.pc.ifEmpty { "your PC" }}…"
        else -> M.offline to "${ui.pc.ifEmpty { "Your PC" }} is out of reach"
    }
    Row(modifier.fillMaxWidth().height(64.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(44.dp).clip(CircleShape).background(M.avatar)) {
            Image(painterResource(R.drawable.momo_face), null, Modifier.size(44.dp), contentScale = ContentScale.Crop)
        }
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text("Momo", style = fredoka(20, 24), color = M.text)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(8.dp).clip(CircleShape).background(dot))
                Spacer(Modifier.width(6.dp))
                Text(text, style = nunito(13, 17), color = M.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
        ThemeButton()
        Spacer(Modifier.width(8.dp))
        Box(
            Modifier.size(44.dp).clip(CircleShape).background(M.surf).clickable(onClickLabel = "Settings", onClick = onSettings),
            contentAlignment = Alignment.Center,
        ) { Icon(Icons.Filled.Settings, "Settings", tint = M.text, modifier = Modifier.size(22.dp)) }
    }
}

/** Day ↔ night in one tap. Shows what you switch to: the moon by day, the sun by night. */
@Composable
private fun ThemeButton() {
    val night = M.bg == NightTokens.bg
    Box(
        Modifier.size(44.dp).clip(CircleShape).background(M.surf)
            .clickable(onClickLabel = if (night) "Switch to day" else "Switch to night") {
                Link.theme = if (night) "day" else "night"
            },
        contentAlignment = Alignment.Center,
    ) {
        androidx.compose.animation.Crossfade(night, label = "theme") { isNight ->
            if (isNight) SunGlyph(M.text, Modifier.size(22.dp)) else MoonGlyph(M.text, M.surf, Modifier.size(22.dp))
        }
    }
}

@Composable
private fun SunGlyph(color: Color, modifier: Modifier) = Canvas(modifier) {
    val c = center
    val r = size.minDimension * 0.2f
    drawCircle(color, r, c)
    val stroke = size.minDimension * 0.09f
    for (i in 0 until 8) {
        val a = Math.toRadians(i * 45.0)
        val dx = kotlin.math.cos(a).toFloat()
        val dy = kotlin.math.sin(a).toFloat()
        val inner = size.minDimension * 0.33f
        val outer = size.minDimension * 0.47f
        drawLine(color, Offset(c.x + dx * inner, c.y + dy * inner), Offset(c.x + dx * outer, c.y + dy * outer), stroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
    }
}

@Composable
private fun MoonGlyph(color: Color, bg: Color, modifier: Modifier) = Canvas(modifier) {
    val r = size.minDimension * 0.4f
    drawCircle(color, r, center)
    drawCircle(bg, r * 0.9f, Offset(center.x + r * 0.55f, center.y - r * 0.4f))
}

@Composable
private fun OfflineChip(ui: LinkUi, state: MomoState) {
    if (ui.conn != Conn.Offline || state.updatedAt == 0L) return
    val at = remember(state.updatedAt) { DateFormat.getTimeInstance(DateFormat.SHORT).format(Date(state.updatedAt)) }
    Row(
        Modifier.padding(top = 8.dp).clip(RoundedCornerShape(999.dp)).background(M.chip).padding(horizontal = 14.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val c = M.soft
        Canvas(Modifier.size(14.dp)) {
            val u = size.width / 24f
            drawCircle(c, 9f * u, Offset(12f * u, 12f * u), style = Stroke(2f * u))
            val p = Path().apply { moveTo(12f * u, 8f * u); lineTo(12f * u, 12f * u); lineTo(14.5f * u, 14f * u) }
            drawPath(p, c, style = Stroke(2f * u, cap = StrokeCap.Round))
        }
        Spacer(Modifier.width(8.dp))
        Text("Showing the last update from $at", style = nunito(12, 16, FontWeight.Bold), color = M.soft)
    }
}

@Composable
private fun MoodImage(mood: String, modifier: Modifier) {
    Crossfade(mood, modifier, animationSpec = tween(450), label = "mood") { m ->
        Image(painterResource(MoodArt[m] ?: R.drawable.momo_idle), "Momo looks $m", Modifier.fillMaxSize(), contentScale = ContentScale.Fit)
    }
}

/** Phone: the mood line above the card, Momo standing at its right edge. */
@Composable
private fun MomoAndTimer(state: MomoState, mood: String) {
    Box(Modifier.fillMaxWidth().padding(top = 12.dp)) {
        Column(Modifier.padding(top = 64.dp)) { TimerCard(state, momoSpace = 96.dp) }
        Text(
            MoodLine[mood].orEmpty(), style = fredoka(17, 22), color = M.text,
            modifier = Modifier.padding(top = 18.dp, start = 4.dp).width(200.dp),
        )
        MoodImage(mood, Modifier.align(Alignment.BottomEnd).offset(x = 6.dp, y = (-6).dp).size(164.dp, 246.dp))
    }
}

@Composable
private fun TimerCard(state: MomoState, momoSpace: Dp) {
    val context = LocalContext.current
    val timer = state.timer
    var now by remember { mutableLongStateOf(SystemClock.elapsedRealtime()) }
    LaunchedEffect(timer) {
        now = SystemClock.elapsedRealtime()
        while (timer?.running == true) {
            delay(250)
            now = SystemClock.elapsedRealtime()
        }
    }
    fun send(action: String) = LinkService.send(context, msg("timer", "action" to action))

    Column(
        Modifier.fillMaxWidth().heightIn(min = 184.dp).clip(RoundedCornerShape(28.dp)).background(M.surf)
            .padding(start = 20.dp, top = 18.dp, bottom = 18.dp, end = 20.dp + momoSpace),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (timer?.kind == "focus") {
                Tomato(16.dp)
                Spacer(Modifier.width(6.dp))
            }
            Text(
                when {
                    timer == null -> "No timer running"
                    timer.paused -> "${timer.label} · paused"
                    else -> timer.label
                },
                style = nunito(13, 17, FontWeight.ExtraBold), color = M.soft,
            )
        }
        Text(
            if (timer == null) "25:00" else formatMs(timer.msNow(now)),
            style = Type.timer, color = if (timer == null) M.soft else M.text, maxLines = 1,
        )
        val progress = timer?.progress(now) ?: 0f
        if (timer == null || timer.total > 0) {
            Box(Modifier.width(156.dp).height(6.dp).clip(RoundedCornerShape(999.dp)).background(M.track)) {
                Box(Modifier.fillMaxHeight().fillMaxWidth(progress).clip(RoundedCornerShape(999.dp)).background(M.roseSoft))
            }
        }
        Spacer(Modifier.height(4.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            val label = when {
                timer == null -> "Focus"
                timer.running -> "Pause"
                else -> "Resume"
            }
            Row(
                Modifier.height(44.dp).clip(RoundedCornerShape(999.dp)).background(M.primary)
                    .clickable { send(if (timer == null) "focus" else "toggle") }
                    .padding(start = 14.dp, end = 18.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                when {
                    timer == null -> Tomato(18.dp, color = M.onPrimary, stem = M.onPrimary)
                    timer.running -> PauseGlyph(M.onPrimary)
                    else -> PlayGlyph(M.onPrimary)
                }
                Text(label, style = nunito(15, 20, FontWeight.ExtraBold), color = M.onPrimary)
            }
            if (timer != null) {
                Box(
                    Modifier.requiredSize(44.dp).clip(CircleShape).background(M.chip)
                        .clickable(onClickLabel = "Stop timer") { send("stop") }
                        .semantics { contentDescription = "Stop timer" },
                    contentAlignment = Alignment.Center,
                ) { StopGlyph(M.text) }
            } else {
                Box(
                    Modifier.height(44.dp).clip(RoundedCornerShape(999.dp)).background(M.chip)
                        .clickable { send("toggle") }.padding(horizontal = 16.dp),
                    contentAlignment = Alignment.Center,
                ) { Text("Start", style = nunito(15, 20, FontWeight.ExtraBold), color = M.text) }
            }
        }
    }
}

@Composable
private fun StatChips(state: MomoState) {
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Chip("${state.doneToday} done today")
        Chip("${focusLabel(state.focusMin)} focus")
        if (state.streak > 0) Chip("${state.streak}-day streak", flame = true)
    }
}

@Composable
private fun Chip(text: String, flame: Boolean = false) {
    Row(
        Modifier.height(32.dp).clip(RoundedCornerShape(999.dp)).background(M.chip).padding(start = if (flame) 10.dp else 12.dp, end = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        if (flame) FlameGlyph()
        Text(text, style = Type.label, color = M.text)
    }
}

@Composable
private fun InputBar(
    value: String,
    onValue: (String) -> Unit,
    placeholder: String,
    leading: Boolean,
    modifier: Modifier = Modifier,
    onSubmit: (() -> Unit)? = null,
) {
    Row(
        modifier.fillMaxWidth().height(52.dp).clip(RoundedCornerShape(20.dp)).background(M.surfHigh)
            .padding(start = 16.dp, end = if (onSubmit == null) 16.dp else 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (leading) Icon(Icons.Filled.Add, null, tint = M.soft, modifier = Modifier.size(18.dp))
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
            if (value.isEmpty()) Text(placeholder, style = nunito(15, 20), color = M.soft.copy(alpha = 0.75f), maxLines = 1)
            BasicTextField(
                value = value,
                onValueChange = onValue,
                singleLine = true,
                textStyle = nunito(15, 20).copy(color = M.text),
                cursorBrush = SolidColor(M.primary),
                keyboardOptions = KeyboardOptions(imeAction = if (onSubmit == null) ImeAction.Search else ImeAction.Send),
                keyboardActions = KeyboardActions(onSend = { onSubmit?.invoke() }),
                modifier = Modifier.fillMaxWidth().semantics { contentDescription = placeholder },
            )
        }
        if (onSubmit != null) Box(
            Modifier.size(40.dp).clip(CircleShape).background(if (value.isBlank()) M.chip else M.primary)
                .clickable(enabled = value.isNotBlank(), onClickLabel = "Send", onClick = onSubmit),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                Icons.AutoMirrored.Filled.ArrowForward, "Send",
                tint = if (value.isBlank()) M.soft else M.onPrimary, modifier = Modifier.size(18.dp),
            )
        }
    }
}

@Composable
private fun QuickAdd() {
    val context = LocalContext.current
    var text by remember { mutableStateOf("") }
    InputBar(text, { text = it }, "Add a task… e.g. Gym kal 7pm !", leading = true) {
        if (text.isNotBlank()) {
            LinkService.send(context, msg("add_task", "text" to text.trim()))
            text = ""
        }
    }
}

private fun LazyListScope.taskSections(state: MomoState) {
    item {
        Row(Modifier.fillMaxWidth().padding(start = 4.dp, end = 4.dp, top = 22.dp, bottom = 8.dp), verticalAlignment = Alignment.Bottom) {
            Text("Today", style = Type.title, color = M.text, modifier = Modifier.weight(1f))
            Text(if (state.today.isEmpty()) "all done" else "${state.today.size} left", style = Type.label, color = M.soft)
        }
    }
    if (state.today.isEmpty()) {
        item { EmptyToday() }
    } else {
        item { TodayList(state.today) }
    }
    if (state.upcoming.isNotEmpty()) {
        item {
            Text("Next", style = Type.title, color = M.text, modifier = Modifier.padding(start = 4.dp, top = 22.dp, bottom = 8.dp))
        }
        items(state.upcoming, key = { "n" + it.id }) { n ->
            val line = M.line
            Row(
                Modifier.fillMaxWidth().height(48.dp).padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                val ring = M.soft
                Canvas(Modifier.size(22.dp)) {
                    drawCircle(
                        ring, size.width / 2 - 1.dp.toPx(),
                        style = Stroke(1.5.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(4f, 4f))),
                    )
                }
                Text(n.title, Modifier.weight(1f), style = nunito(15, 20), color = M.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Box(
                    Modifier.height(24.dp).clip(RoundedCornerShape(999.dp)).background(M.chip).padding(horizontal = 10.dp),
                    contentAlignment = Alignment.Center,
                ) { Text(n.whenLabel, style = Type.caption, color = M.text) }
            }
            HorizontalDivider(color = line)
        }
    }
}

@Composable
private fun EmptyToday() {
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp)).background(M.surf).padding(horizontal = 20.dp, vertical = 22.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Flower(34.dp, hole = M.surf)
        Column {
            Text("Nothing left for today ♡", style = Type.title, color = M.text)
            Text("Rest a little. Momo's proud of you.", style = nunito(13, 17), color = M.soft, modifier = Modifier.padding(top = 2.dp))
        }
    }
}

@Composable
private fun TodayList(tasks: List<TaskItem>) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var ticking by remember { mutableStateOf<String?>(null) }
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp)).background(M.surf).padding(vertical = 4.dp)) {
        tasks.forEach { task ->
            TaskRow(task, ticking == task.id) {
                if (ticking != null) return@TaskRow
                ticking = task.id
                LinkService.send(context, msg("toggle_task", "id" to task.id))
                scope.launch {
                    delay(420)
                    Link.markDone(task.id)
                    ticking = null
                }
            }
        }
    }
}

@Composable
private fun TaskRow(task: TaskItem, ticking: Boolean, onTick: () -> Unit) {
    val fill by animateColorAsState(
        when {
            ticking -> M.primary
            task.high -> M.roseSoft.copy(alpha = 0.18f)
            else -> Color.Transparent
        },
        tween(200), label = "ring",
    )
    val scale by animateFloatAsState(if (ticking) 1.12f else 1f, tween(200), label = "scale")
    Row(
        Modifier.fillMaxWidth().height(52.dp).clickable(onClickLabel = "Tick off ${task.title}", onClick = onTick).padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Box(
            Modifier.size(22.dp).scale(scale).clip(CircleShape).background(fill)
                .border(
                    when {
                        ticking -> 2.dp
                        task.high -> 2.5.dp
                        else -> 1.75.dp
                    },
                    if (ticking || task.high) M.primary else M.ring, CircleShape,
                ),
            contentAlignment = Alignment.Center,
        ) {
            if (ticking) Icon(Icons.Filled.Check, null, tint = M.onPrimary, modifier = Modifier.size(14.dp))
        }
        Text(
            task.title, Modifier.weight(1f), style = Type.bodyLarge,
            color = if (ticking) M.text.copy(alpha = 0.45f) else M.text, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
        Text(
            if (task.overdue) "overdue" else task.time,
            style = nunito(13, 17, FontWeight.ExtraBold).copy(fontFeatureSettings = "tnum"),
            color = if (task.overdue) M.primary else M.soft,
        )
    }
}

// ---- settings -------------------------------------------------------------------------------

@Composable
fun SettingsScreen(ui: LinkUi, onBack: () -> Unit, onApps: () -> Unit) {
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
        Row(Modifier.padding(horizontal = 12.dp).height(64.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier.size(44.dp).clip(CircleShape).background(M.surf).clickable(onClickLabel = "Back", onClick = onBack),
                contentAlignment = Alignment.Center,
            ) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back", tint = M.text, modifier = Modifier.size(22.dp)) }
            Spacer(Modifier.width(12.dp))
            Text("Settings", style = Type.headline, color = M.text)
        }
        Column(
            Modifier.padding(horizontal = 20.dp).widthIn(max = 640.dp).padding(top = 8.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Section("Theme") {
                val theme by Link.themeFlow.collectAsStateWithLifecycle()
                val modes = listOf("auto" to "Auto", "day" to "Day", "night" to "Night")
                SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                    modes.forEachIndexed { i, (key, label) ->
                        SegmentedButton(
                            selected = theme == key,
                            onClick = { Link.theme = key },
                            shape = SegmentedButtonDefaults.itemShape(i, modes.size),
                            colors = SegmentedButtonDefaults.colors(
                                activeContainerColor = M.chip, activeContentColor = M.text,
                                inactiveContainerColor = Color.Transparent, inactiveContentColor = M.soft,
                                activeBorderColor = M.line, inactiveBorderColor = M.line,
                            ),
                        ) { Text(label, style = nunito(14, 18, FontWeight.ExtraBold), maxLines = 1) }
                    }
                }
                Text("Auto follows your phone's dark mode. The sun and moon button on the home screen switches too.", style = nunito(12, 16), color = M.soft)
            }
            Section("Momo's reminders on this device") {
                Text("Task reminders, finished timers and breaks from your PC.", style = Type.body, color = M.soft)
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
                            colors = SegmentedButtonDefaults.colors(
                                activeContainerColor = M.chip, activeContentColor = M.text,
                                inactiveContainerColor = Color.Transparent, inactiveContentColor = M.soft,
                                activeBorderColor = M.line, inactiveBorderColor = M.line,
                            ),
                        ) { Text(label, style = nunito(14, 18, FontWeight.ExtraBold), maxLines = 1) }
                    }
                }
                Text("“When I'm away” means after 5 minutes without using the PC.", style = nunito(12, 16), color = M.soft)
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
            Section("Notifications & clipboard") {
                var notif by remember { mutableStateOf(Link.notifEnabled) }
                var clip by remember { mutableStateOf(Link.clipReceive) }
                val access = remember(tick) { NotifListener.hasAccess(context) }
                val lifecycle = androidx.lifecycle.compose.LocalLifecycleOwner.current
                androidx.compose.runtime.DisposableEffect(lifecycle) {
                    val obs = androidx.lifecycle.LifecycleEventObserver { _, e ->
                        if (e == androidx.lifecycle.Lifecycle.Event.ON_RESUME) tick++
                    }
                    lifecycle.lifecycle.addObserver(obs)
                    onDispose { lifecycle.lifecycle.removeObserver(obs) }
                }
                ToggleRow("Notifications on the PC", "Messages from the apps you pick show up on your PC", notif && access) { on ->
                    if (on && !access) {
                        context.startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))
                    }
                    notif = on; Link.notifEnabled = on
                }
                if (notif && !access) {
                    Text("Allow Momo Link under “Notification access”, then come back.", style = nunito(12, 16, FontWeight.Bold), color = M.primary)
                }
                if (notif && access) {
                    val count = Link.notifApps.size
                    val all = Link.notifAll
                    Row(
                        Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(M.surfHigh)
                            .clickable(onClick = onApps).padding(horizontal = 16.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(1f)) {
                            Text("Which apps", style = Type.bodyLarge, color = M.text)
                            Text(
                                when {
                                    all -> "All apps (silent ones stay on the phone)"
                                    count == 0 -> "None picked: nothing is sent"
                                    else -> "$count app${if (count == 1) "" else "s"} picked"
                                },
                                style = nunito(13, 17), color = if (!all && count == 0) M.primary else M.soft,
                            )
                        }
                        Icon(Icons.AutoMirrored.Filled.ArrowForward, null, tint = M.soft, modifier = Modifier.size(20.dp))
                    }
                }
                ToggleRow("Clipboard from the PC", "Text you copy on the PC lands on this device's clipboard", clip) {
                    clip = it; Link.clipReceive = it
                }
                Text(
                    "To send this device's clipboard: the “Send clipboard” Quick Settings tile, the button on the Momo Link notification, or Share → Send to PC.",
                    style = nunito(13, 17), color = M.soft,
                )
                if (android.os.Build.VERSION.SDK_INT >= 33) {
                    OutlinedButton(
                        onClick = {
                            context.getSystemService(android.app.StatusBarManager::class.java).requestAddTileService(
                                io.github.prabhu_mishra.momolink.ClipTileService.component(context),
                                "Send clipboard",
                                android.graphics.drawable.Icon.createWithResource(context, R.drawable.ic_stat_momo),
                                context.mainExecutor,
                            ) {}
                        },
                        shape = RoundedCornerShape(999.dp),
                        border = androidx.compose.foundation.BorderStroke(1.dp, M.line),
                    ) { Text("Add the tile to Quick Settings", style = nunito(14, 18, FontWeight.ExtraBold), color = M.text) }
                }
            }
            Section("Focus") {
                val nm = context.getSystemService(NotificationManager::class.java)
                val granted = remember(tick) { nm.isNotificationPolicyAccessGranted }
                ToggleRow("Do Not Disturb during focus", "While Momo's focus timer runs, this device goes quiet", dnd && granted) { on ->
                    if (on && !granted) {
                        context.startActivity(Intent(Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS))
                        tick++
                    }
                    dnd = on; Link.dndFocus = on; prefsChanged()
                }
                if (dnd && !granted) {
                    Text("Allow Momo Link under “Do Not Disturb access”, then come back.", style = nunito(12, 16, FontWeight.Bold), color = M.primary)
                }
            }
            Section("Stay connected") {
                val pm = context.getSystemService(PowerManager::class.java)
                val ignoring = remember(tick) { pm.isIgnoringBatteryOptimizations(context.packageName) }
                Text(
                    if (ignoring) "Momo Link may run in the background ✓"
                    else "Android may pause Momo Link to save battery, so reminders arrive late.",
                    style = Type.body, color = M.soft,
                )
                if (!ignoring) {
                    OutlinedButton(
                        onClick = {
                            context.startActivity(
                                Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:${context.packageName}")),
                            )
                            tick++
                        },
                        shape = RoundedCornerShape(999.dp),
                        border = androidx.compose.foundation.BorderStroke(1.dp, M.line),
                    ) { Text("Allow background use", style = nunito(14, 18, FontWeight.ExtraBold), color = M.text) }
                }
            }
            Section("Paired PC", last = true) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Flower(28.dp, hole = M.surf)
                    Spacer(Modifier.width(12.dp))
                    Column {
                        Text(ui.pc.ifEmpty { "Unknown" }, style = Type.title, color = M.text)
                        Text(Link.hosts.joinToString(" · "), style = nunito(12, 16), color = M.soft)
                    }
                }
                TextButton(
                    onClick = {
                        LinkService.start(context, LinkService.ACTION_STOP)
                        Link.forget()
                        onBack()
                    },
                    colors = ButtonDefaults.textButtonColors(contentColor = M.primary),
                ) { Text("Unpair this device", style = nunito(14, 18, FontWeight.ExtraBold)) }
                Text("Also remove it on the PC under Settings → Devices.", style = nunito(12, 16), color = M.soft)
            }
            Spacer(Modifier.height(30.dp))
        }
    }
}

@Composable
private fun Section(title: String, last: Boolean = false, content: @Composable () -> Unit) {
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(28.dp)).background(M.surf).padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(title, style = Type.title, color = M.text)
        content()
    }
}

@Composable
private fun ToggleRow(title: String, detail: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(title, style = Type.bodyLarge, color = M.text)
            Text(detail, style = nunito(13, 17), color = M.soft)
        }
        Spacer(Modifier.width(12.dp))
        Switch(checked = checked, onCheckedChange = onChange)
    }
}

/** True when the app may post notifications (Android 13+ asks). */
fun Context.canNotify() = checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

// ---- choosing apps for notifications ----------------------------------------------------------

private data class AppEntry(val pkg: String, val label: String, val icon: androidx.compose.ui.graphics.ImageBitmap?)

@Composable
fun AppPickerScreen(onBack: () -> Unit) {
    val context = LocalContext.current
    var apps by remember { mutableStateOf<List<AppEntry>?>(null) }
    var chosen by remember { mutableStateOf(Link.notifApps) }
    var all by remember { mutableStateOf(Link.notifAll) }
    var query by remember { mutableStateOf("") }
    LaunchedEffect(Unit) {
        apps = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
            val pm = context.packageManager
            val launcher = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
            pm.queryIntentActivities(launcher, 0)
                .map { it.activityInfo.applicationInfo }
                .filter { it.packageName != context.packageName }
                .distinctBy { it.packageName }
                .map { info ->
                    val icon = runCatching {
                        pm.getApplicationIcon(info).toBitmap(96, 96).asImageBitmap()
                    }.getOrNull()
                    AppEntry(info.packageName, pm.getApplicationLabel(info).toString(), icon)
                }
                .sortedBy { it.label.lowercase() }
        }
    }
    fun toggle(pkg: String) {
        chosen = if (pkg in chosen) chosen - pkg else chosen + pkg
        Link.notifApps = chosen
    }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.padding(horizontal = 12.dp).height(64.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier.size(44.dp).clip(CircleShape).background(M.surf).clickable(onClickLabel = "Back", onClick = onBack),
                contentAlignment = Alignment.Center,
            ) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back", tint = M.text, modifier = Modifier.size(22.dp)) }
            Spacer(Modifier.width(12.dp))
            Column {
                Text("Which apps", style = Type.headline, color = M.text)
                Text("Whose notifications go to the PC", style = nunito(13, 17), color = M.soft)
            }
        }
        Row(
            Modifier.padding(horizontal = 20.dp).fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(M.surf)
                .clickable { all = !all; Link.notifAll = all }.padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text("All apps", style = Type.bodyLarge, color = M.text)
                Text(
                    if (all) "Everything except silent and system notifications. Turn off to pick apps."
                    else "Only the apps you switch on below",
                    style = nunito(13, 17), color = M.soft,
                )
            }
            Switch(checked = all, onCheckedChange = { all = it; Link.notifAll = it })
        }
        if (all) return@Column
        Spacer(Modifier.height(12.dp))
        InputBar(query, { query = it }, "Search apps", leading = false, modifier = Modifier.padding(horizontal = 20.dp))
        val list = apps
        if (list == null) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { Text("Loading apps…", style = Type.body, color = M.soft) }
            return@Column
        }
        val shown = list.filter { query.isBlank() || it.label.contains(query.trim(), ignoreCase = true) }
            .sortedByDescending { it.pkg in Link.notifApps }
        LazyColumn(
            Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 12.dp, bottom = 40.dp),
        ) {
            items(shown, key = { it.pkg }) { app ->
                Row(
                    Modifier.fillMaxWidth().height(60.dp).clip(RoundedCornerShape(16.dp))
                        .clickable { toggle(app.pkg) }.padding(horizontal = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    val icon = app.icon
                    if (icon != null) {
                        Image(icon, null, Modifier.size(36.dp).clip(RoundedCornerShape(10.dp)))
                    } else {
                        Box(Modifier.size(36.dp).clip(RoundedCornerShape(10.dp)).background(M.chip))
                    }
                    Text(app.label, Modifier.weight(1f), style = Type.bodyLarge, color = M.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Switch(checked = app.pkg in chosen, onCheckedChange = { toggle(app.pkg) })
                }
            }
        }
    }
}
