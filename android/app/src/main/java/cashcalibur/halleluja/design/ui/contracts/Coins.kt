package cashcalibur.halleluja.design.ui.contracts

import android.view.WindowManager
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.unit.dp
import androidx.compose.ui.util.lerp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties
import cashcalibur.halleluja.design.ui.pace
import io.github.junkerderprovinz.glimstone.GlimTheme
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin

private const val COINS = 14
private const val LATER_MS = 24

/** The part of its flight after which a coin falls. */
private const val TOP = 0.45f
private val LEAP = CubicBezierEasing(0.1f, 0.7f, 0.3f, 1f)
private val FALL = CubicBezierEasing(0.4f, 0f, 1f, 1f)
private val GOLD = Color(0xFFF6BE3B)
private val RIM = Color(0xFFC98712)

/** Has coins jump out of a goal once something was put aside for it. */
internal class Cheer {
    var count by mutableIntStateOf(0)
        private set
    private var shown = 0

    fun start() {
        count++
    }

    /** Whether there is something to cheer that nobody has seen yet. */
    fun isDue(): Boolean = (count > shown).also { shown = count }
}

@Composable
internal fun rememberCheer(): Cheer = remember { Cheer() }

/** The picture of a goal, out of which the coins of [cheer] jump. */
@Composable
internal fun Coins(cheer: Cheer, picture: @Composable () -> Unit) = Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
    picture()
    val ms = GlimTheme.motion.pace.coin * 6 / 10
    val all = ms + COINS * LATER_MS
    var now by remember { mutableFloatStateOf(all.toFloat()) }
    LaunchedEffect(cheer.count) {
        if (cheer.isDue() && ms > 0) animate(0f, all.toFloat(), animationSpec = tween(all, easing = LinearEasing)) { value, _ -> now = value }
    }
    if (now < all) {
        // In a window of its own, since the scrolling part of the sheet would cut the coins off.
        val flags = WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS
        Popup(Alignment.Center, properties = PopupProperties(flags)) {
            Canvas(Modifier.size(420.dp)) { repeat(COINS) { coin(it, (now / (ms + it * LATER_MS)).coerceAtMost(1f)) } }
        }
    }
}

/** The coin with the number [i] at [time] of its flight: up in a fan while it turns, then down and out of sight. */
private fun DrawScope.coin(i: Int, time: Float) {
    val at = LEAP.transform(time)
    val rises = at < TOP
    val part = if (rises) at / TOP else FALL.transform((at - TOP) / (1 - TOP))
    val angle = -PI.toFloat() * (0.12f + 0.76f * i / (COINS - 1))
    val far = 70 + i * 37 % 50
    val (x, y) = cos(angle) * far to sin(angle) * far
    val place = if (rises) Offset(x * part, y * part) else Offset(lerp(x, x * 1.5f, part), lerp(y, y + 190, part))
    val turned = i * 60 + if (rises) lerp(-i * 60f, 360f, part) else lerp(360f, 900f, part)
    val size = 22 * if (rises) lerp(0.3f, 1f, part) else 1f
    val alpha = if (rises) 1f else 1 - part
    fun disc(color: Color, wide: Float) {
        val box = Size(wide * abs(cos(turned * PI.toFloat() / 180)), wide) * density
        drawOval(color, center + place * density - Offset(box.width, box.height) / 2f, box, alpha)
    }
    disc(RIM, size)
    disc(GOLD, size * 0.88f)
}
