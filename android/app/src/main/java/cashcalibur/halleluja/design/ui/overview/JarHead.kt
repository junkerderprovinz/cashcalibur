package cashcalibur.halleluja.design.ui.overview

import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.view.Surface
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.rotateRad
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.logic.CoinJar
import cashcalibur.halleluja.design.logic.Finger
import cashcalibur.halleluja.design.logic.coinWorth
import cashcalibur.halleluja.design.logic.currencySign
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.freeLabel
import cashcalibur.halleluja.design.logic.freeLine
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Aside
import cashcalibur.halleluja.design.ui.pace
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.isLight
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlinx.coroutines.channels.Channel

/** The free amount as gold coins in a glass, with silver ones for what is still to be debited. */
@Composable
internal fun JarHead() = HeadFrame {
    val books = App.books
    val free = books.free
    val each = coinWorth(free.left.coerceAtLeast(0) + free.owed)
    val gold = (free.left.toDouble() / each).roundToInt().coerceAtLeast(0)
    val silver = (free.owed.toDouble() / each).roundToInt()
    val said = t("A jar of coins, each one stands for {sum}. {gold} are free, {grey} are still to be debited.", "sum" to euros(each), "gold" to gold, "grey" to silver)
    FreeFigure(books.freeLabel, free.left, books.freeLine)
    Glass(gold, silver, Modifier.padding(top = 8.dp).semantics { contentDescription = said; role = Role.Image })
    Row(Modifier.padding(top = 10.dp, bottom = 6.dp).clearAndSetSemantics {}, Arrangement.spacedBy(20.dp)) {
        Key(Metal.Gold, t("free"))
        Key(Metal.Silver, t("still to be debited"))
    }
    Aside(t("Each coin stands for {sum}. {tap} the jar and watch them tumble.", "sum" to euros(each), "tap" to t("Tap")), align = TextAlign.Center)
}

@Composable
private fun Key(metal: Metal, name: String) = Row(horizontalArrangement = Arrangement.spacedBy(7.dp), verticalAlignment = Alignment.CenterVertically) {
    Box(Modifier.size(14.dp).drawBehind { drawCircle(metal.face(size)) })
    Words(name, 13)
}

/** The glass and its coins, which move for as long as somebody can see them and something keeps them awake. */
@Composable
private fun Glass(gold: Int, silver: Int, modifier: Modifier) {
    val density = LocalDensity.current
    val measurer = rememberTextMeasurer()
    val sign = currencySign()
    val isLight = GlimTheme.colors.isLight
    val pourMs = GlimTheme.motion.pace.coin
    val moves = pourMs > 0
    val jar = remember(gold, silver, pourMs) { CoinJar(gold, silver, pourMs).apply { if (!moves) settle() } }
    val faces = remember(jar.radius, sign, density) { Metal.entries.map { coinFace(it, with(density) { jar.radius.dp.toPx() }, sign, density, measurer) } }
    val frame = remember { mutableLongStateOf(0) }
    val woken = remember(jar) { Channel<Unit>(Channel.CONFLATED) }
    fun wake() {
        jar.wake()
        woken.trySend(Unit)
    }
    if (moves) {
        LaunchedEffect(jar) {
            while (true) {
                var last = withFrameNanos { it }
                while (!jar.isCalm) {
                    withFrameNanos {
                        jar.run((it - last) / 1e6)
                        last = it
                        frame.longValue = it
                    }
                }
                woken.receive()
            }
        }
        Leaning { lean ->
            if (abs(lean - jar.lean) > 0.06) {
                jar.lean = lean
                wake()
            }
        }
    }
    val touched = if (!moves) Modifier else Modifier
        .pointerInput(jar) {
            awaitPointerEventScope {
                while (true) {
                    val change = awaitPointerEvent().changes.first()
                    jar.finger = if (change.pressed) Finger(change.position.x.toDp().value.toDouble(), change.position.y.toDp().value.toDouble()) else null
                    wake()
                }
            }
        }
        .sloshing(jar) { by ->
            jar.slosh(by)
            wake()
        }
    Canvas(modifier.size(CoinJar.WIDTH.dp, CoinJar.HEIGHT.dp).then(touched)) {
        frame.longValue
        for (coin in jar.coins) {
            val face = faces[if (coin.silver) Metal.Silver.ordinal else Metal.Gold.ordinal]
            val at = Offset(coin.x.dp.toPx(), coin.y.dp.toPx())
            rotateRad(coin.turn.toFloat(), at) { drawImage(face, at - Offset(face.width / 2f, face.height / 2f)) }
        }
        drawGlass(isLight)
    }
}

/** Tells how far the glass has been carried to the side, in dp. */
@Composable
private fun Modifier.sloshing(jar: CoinJar, onMove: (Double) -> Unit): Modifier {
    val was = remember(jar) { doubleArrayOf(Double.NaN) }
    val density = LocalDensity.current.density
    return onGloballyPositioned {
        val x = it.positionInWindow().x / density.toDouble()
        val by = was[0] - x
        was[0] = x
        if (!by.isNaN() && by != 0.0) onMove(by)
    }
}

private val MOST_TILTED = sin(Math.PI / 3)

/** Tells which way the phone leans as it is held, from -1 to 1. */
@Composable
private fun Leaning(onLean: (Double) -> Unit) {
    val view = LocalView.current
    val told by rememberUpdatedState(onLean)
    DisposableEffect(view) {
        val sensors = view.context.getSystemService(SensorManager::class.java)
        val listener = object : SensorEventListener {
            override fun onSensorChanged(event: SensorEvent) {
                val (x, y) = event.values
                val side = when (view.display?.rotation) {
                    Surface.ROTATION_90 -> y
                    Surface.ROTATION_180 -> x
                    Surface.ROTATION_270 -> -y
                    else -> -x
                }
                told((side / SensorManager.GRAVITY_EARTH.toDouble()).coerceIn(-MOST_TILTED, MOST_TILTED))
            }

            override fun onAccuracyChanged(sensor: Sensor, accuracy: Int) = Unit
        }
        sensors.getDefaultSensor(Sensor.TYPE_GRAVITY)?.let { sensors.registerListener(listener, it, SensorManager.SENSOR_DELAY_GAME) }
        onDispose { sensors.unregisterListener(listener) }
    }
}

private fun DrawScope.drawGlass(isLight: Boolean) {
    val rim = if (isLight) Color(0xFF5A6E7D) else Color(0xFFDCEBF5)
    val line = 3.dp.toPx()
    val box = Rect(6.dp.toPx(), 34.dp.toPx(), size.width - 6.dp.toPx(), size.height - 6.dp.toPx())
    val shoulder = CornerRadius(40.dp.toPx())
    val foot = CornerRadius(54.dp.toPx())
    val body = Path().apply { addRoundRect(RoundRect(box, shoulder, shoulder, foot, foot)) }
    drawPath(
        body,
        Brush.horizontalGradient(
            0f to Color.White.copy(alpha = if (isLight) 0.5f else 0.1f),
            0.07f to Color.White.copy(alpha = if (isLight) 0.5f else 0.1f),
            0.16f to Color.Transparent,
            0.8f to Color.Transparent,
            1f to if (isLight) Color(0x2E788C9B) else Color.White.copy(alpha = 0.07f),
            startX = box.left,
            endX = box.right,
        ),
    )
    drawPath(body, Brush.verticalGradient(0.82f to Color.Transparent, 1f to rim.copy(alpha = if (isLight) 0.2f else 0.1f), startY = box.top, endY = box.bottom))
    // The glass is open at the top, where only its rim lies.
    clipRect(top = box.top + line) {
        drawPath(Path().apply { addRoundRect(RoundRect(box.deflate(line / 2), shoulder, shoulder, foot, foot)) }, rim.copy(alpha = if (isLight) 0.45f else 0.32f), style = Stroke(line))
    }
    drawRoundRect(
        Brush.verticalGradient(listOf(Color.White.copy(alpha = 0.75f), Color.White.copy(alpha = 0.05f)), 72.dp.toPx(), 164.dp.toPx()),
        Offset(24.dp.toPx(), 72.dp.toPx()),
        Size(12.dp.toPx(), 92.dp.toPx()),
        CornerRadius(6.dp.toPx()),
    )
    val neck = Offset(36.dp.toPx(), 12.dp.toPx())
    val wide = Size(size.width - 72.dp.toPx(), 24.dp.toPx())
    val round = CornerRadius(12.dp.toPx())
    drawRoundRect(Brush.verticalGradient(listOf(Color.White.copy(alpha = if (isLight) 0.6f else 0.16f), Color.Transparent), neck.y, neck.y + wide.height), neck, wide, round)
    drawRoundRect(rim.copy(alpha = if (isLight) 0.5f else 0.4f), neck + Offset(line / 2, line / 2), Size(wide.width - line, wide.height - line), CornerRadius(12.dp.toPx() - line / 2), style = Stroke(line))
}
