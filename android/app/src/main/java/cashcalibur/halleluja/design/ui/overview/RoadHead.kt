package cashcalibur.halleluja.design.ui.overview

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.PathMeasure
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.logic.Free
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Road
import cashcalibur.halleluja.design.logic.currencySign
import cashcalibur.halleluja.design.logic.dayAt
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.freeLabel
import cashcalibur.halleluja.design.logic.freeLine
import cashcalibur.halleluja.design.logic.leftIn
import cashcalibur.halleluja.design.logic.leftLabel
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.nextDayOf
import cashcalibur.halleluja.design.logic.shareOf
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.stepped
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Aside
import cashcalibur.halleluja.design.ui.pace
import cashcalibur.halleluja.design.ui.paced
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimType
import io.github.junkerderprovinz.glimstone.isLight
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

private val COIN = 42.dp
private val GRIP = 56.dp
private val WIDE = 600.dp
private val ROLL = CubicBezierEasing(0.33f, 1f, 0.68f, 1f)

/** The coin on the road: where it is, and which day it was sent to. It stays [away] until it is tapped. */
private class Rider(private val scope: CoroutineScope, private val coinMs: Int) {
    val at = Animatable(if (coinMs == 0) Road.HERE else 0f)
    var day by mutableIntStateOf(0)
        private set
    var held by mutableStateOf(false)
    var away by mutableStateOf(false)
        private set
    private var rolling: Job? = null

    fun roll(to: Float, share: Float) {
        rolling?.cancel()
        rolling = scope.launch { if (coinMs == 0) at.snapTo(to) else at.animateTo(to, paced((coinMs * share).toInt(), ROLL)) }
    }

    fun drag(to: Float, days: Int) {
        rolling?.cancel()
        rolling = scope.launch { at.snapTo(to) }
        day = dayAt(to, days)
    }

    fun send(to: Int, days: Int, share: Float) {
        day = to
        away = to > 0
        roll(shareOf(to, days), share)
    }

    fun back() {
        held = false
        send(0, 1, 0.35f)
    }
}

/** The road to payday, on which a coin rolls ahead to any day before it. */
@Composable
internal fun RoadHead() = HeadFrame {
    val books = App.books
    val free = books.free
    val coinMs = GlimTheme.motion.pace.coin
    val scope = rememberCoroutineScope()
    val rider = remember(coinMs) { Rider(scope, coinMs) }
    LaunchedEffect(rider) { rider.roll(Road.HERE, 1f) }
    val day = rider.day.coerceAtMost(free.days)
    val then = nextDayOf(Now.today, day)
    val left = free.leftIn(day)
    FreeFigure(
        if (day == 0) books.freeLabel else books.leftLabel(left, then.takeIf { day < free.days }),
        left,
        if (day == 0) books.freeLine else t("If you keep spending as you have so far"),
    )
    BoxWithConstraints(Modifier.toEdges().fillMaxWidth()) {
        val road = if (maxWidth < WIDE) Road.SMALL else Road.LARGE
        val scale = constraints.maxWidth / road.width
        Box(Modifier.fillMaxWidth().aspectRatio(road.width / road.height).pointerInput(road, scale, rider, free.days) { steer(road, scale, rider, free.days) }) {
            Pavement(road, rider)
            RoadEnd(road, scale)
            free.debits.forEachIndexed { i, debit -> Stop(debit, i, road, scale, free.days) { rider.at.value } }
            Coin(road, scale, rider, free, day, then)
        }
    }
    val tap = "tap" to t("Tap")
    Aside(if (rider.away) t("{tap} the coin and it rolls back to today.", tap) else t("{tap} the road or drag the coin to see what will be left on that day.", tap), align = TextAlign.Center)
}

/** The road runs from one edge of the screen to the other. */
private fun Modifier.toEdges() = layout { measurable, constraints ->
    val side = 12.dp.roundToPx()
    val wide = constraints.maxWidth + side * 2
    val placeable = measurable.measure(constraints.copy(minWidth = wide, maxWidth = wide))
    layout(constraints.maxWidth, placeable.height) { placeable.place(-side, 0) }
}

/** A finger on the coin takes it along until it lets go. A tap beside it sends the coin there. */
private suspend fun PointerInputScope.steer(road: Road, scale: Float, rider: Rider, days: Int) = awaitEachGesture {
    val down = awaitFirstDown()
    val coin = road.spot(rider.at.value)
    if (hypot(down.position.x - coin.x * scale, down.position.y - coin.y * scale) > GRIP.toPx() / 2) {
        waitForUpOrCancellation()?.let { rider.send(dayAt(road.shareAt(it.position.x / scale), days), days, 0.35f) }
        return@awaitEachGesture
    }
    down.consume()
    rider.held = true
    try {
        while (true) {
            val change = awaitPointerEvent().changes.find { it.id == down.id } ?: break
            if (!change.pressed) break
            if (change.position != change.previousPosition) rider.drag(road.shareAt(change.position.x / scale), days)
            change.consume()
        }
    } finally {
        rider.back()
    }
}

/** Puts a part where [spot] says from its own size, measured from the start of the road. */
internal fun Modifier.at(spot: Density.(width: Int, height: Int) -> Offset) = layout { measurable, constraints ->
    val placeable = measurable.measure(constraints.copy(minWidth = 0, minHeight = 0))
    layout(placeable.width, placeable.height) {
        val (x, y) = spot(placeable.width, placeable.height)
        placeable.placeWithLayer(x.roundToInt(), y.roundToInt())
    }
}

@Composable
private fun Pavement(road: Road, rider: Rider) {
    val c = GlimTheme.colors
    val path = remember(road) {
        Path().apply {
            road.points.forEachIndexed { i, p -> if (i == 0) moveTo(p.x, p.y) else lineTo(p.x, p.y) }
        }
    }
    val measure = remember(path) { PathMeasure().apply { setPath(path, false) } }
    val gone = remember(path) { Path() }
    val edge = if (c.isLight) Color(0xFFBDB8AB) else Color(0xFF211F1B)
    val top = if (c.isLight) Color(0xFFDEDAD0) else Color(0xFF3B3832)
    val line = Color.White.copy(alpha = if (c.isLight) 0.85f else 0.4f)
    Box(
        Modifier.fillMaxSize().drawBehind {
            gone.reset()
            measure.getSegment(0f, road.lengthTo(rider.at.value), gone)
            scale(size.width / road.width, Offset.Zero) {
                val wide = Stroke(30f, join = StrokeJoin.Round)
                translate(top = 6f) {
                    drawPath(path, edge, style = wide)
                    drawPath(gone, lerp(Color.Black, c.accent, 0.62f), style = wide)
                }
                drawPath(path, top, style = wide)
                drawPath(gone, c.accent, style = wide)
                drawPath(path, line, style = Stroke(2.5f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(9f, 12f))))
            }
        },
    )
}

@Composable
private fun BoxScope.Coin(road: Road, scale: Float, rider: Rider, free: Free, day: Int, then: String) {
    val measurer = rememberTextMeasurer()
    val sign = measurer.measure(currencySign(), glimType(20.sp, 0f, GlimType.strong, Color(0xFF8A5605)))
    val label = t("Look ahead to a day before payday")
    val left = free.leftIn(day)
    val said = when {
        day == 0 -> "${t("Today")}, ${if (left < 0) t("{sum} short", "sum" to money(-left)) else money(left)}"
        left < 0 -> t("{day}, about {sum} short", "day" to shortDay(then), "sum" to euros(abs(left)))
        else -> t("{day}, about {sum}", "day" to shortDay(then), "sum" to euros(left))
    }
    val send by rememberUpdatedState { to: Float -> rider.send(to.roundToInt().coerceIn(0, free.days), free.days, 0.2f) }
    Box(
        Modifier
            .align(Alignment.TopStart)
            .at { width, height -> road.spot(rider.at.value).let { Offset(it.x * scale - width / 2f, it.y * scale - height / 2f) } }
            .size(GRIP)
            .semantics {
                contentDescription = label
                stateDescription = said
                progressBarRangeInfo = ProgressBarRangeInfo(day.toFloat(), 0f..free.days.toFloat(), (free.days - 1).coerceAtLeast(0))
                setProgress { send(stepped(it, day).toFloat()); true }
            }
            .graphicsLayer { if (rider.held) { scaleX = 1.18f; scaleY = 1.18f } }
            .padding((GRIP - COIN) / 2)
            .drawBehind {
                drawCoin()
                val turned = (road.lengthTo(rider.at.value) - road.lengthTo(Road.HERE)) / 20 * 57.3f
                rotate(turned) { drawText(sign, topLeft = center - Offset(sign.size.width / 2f, sign.size.height / 2f)) }
            },
    )
}
