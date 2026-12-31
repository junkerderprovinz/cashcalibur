package cashcalibur.halleluja.design.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.logic.currencySign
import cashcalibur.halleluja.design.logic.stepped
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimType
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** Runs from 0 to [share] when it appears and on from there with every change. */
@Composable
fun drawnTo(share: Float): State<Float> {
    val motion = GlimTheme.motion
    val at = remember { Animatable(if (motion.pace.draw == 0) share else 0f) }
    LaunchedEffect(share) { at.animateTo(share, paced(motion.pace.draw, motion.ease)) }
    return at.asState()
}

private fun part(share: Double): Float = share.coerceIn(0.0, 1.0).toFloat()

/** How far something is. A [mark] stands for where it should be by today, and one that is [over] turns red. */
@Composable
fun Bar(share: Double, modifier: Modifier = Modifier, tint: Color? = null, mark: Double? = null, over: Boolean = false) = Tinted(tint) {
    val c = GlimTheme.colors
    val at = drawnTo(part(share))
    Canvas(modifier.fillMaxWidth().height(8.dp)) {
        val round = CornerRadius(4.dp.toPx())
        drawRoundRect(c.stoneSurface3, cornerRadius = round)
        clipRect(right = size.width * at.value) { drawRoundRect(if (over) c.statusFailSolid else c.accent, cornerRadius = round) }
        if (mark != null) {
            val wide = 2.dp.toPx()
            val out = 3.dp.toPx()
            drawRect(c.stoneText, Offset((size.width * part(mark) - wide / 2).coerceIn(0f, size.width - wide), -out), Size(wide, size.height + out * 2))
        }
    }
}

@Composable
private fun Around(share: Double, line: Float, box: Float, color: Color, modifier: Modifier, content: @Composable () -> Unit) {
    val rest = GlimTheme.colors.stoneSurface3
    val at = drawnTo(part(share))
    Box(modifier.clearAndSetSemantics {}, contentAlignment = Alignment.Center) {
        Canvas(Modifier.matchParentSize()) {
            val width = line / box * size.width
            val inset = Offset(width / 2, width / 2)
            val ring = Size(size.width - width, size.height - width)
            drawArc(rest, 0f, 360f, false, inset, ring, style = Stroke(width))
            if (at.value > 0) drawArc(color, -90f, 360 * at.value, false, inset, ring, style = Stroke(width, cap = StrokeCap.Round))
        }
        content()
    }
}

/** A category inside the ring that shows how much of its limit is used up. */
@Composable
fun Ring(share: Double, category: String, over: Boolean, modifier: Modifier = Modifier) {
    val c = GlimTheme.colors
    val tint = App.books.category(category)?.let { tintOf(it.hue) } ?: c.accent
    Around(share, 5f, 58f, if (over) c.statusFailSolid else tint, modifier.size(80.dp)) { CategoryTile(category) }
}

/** A picture inside the ring that shows how far it is. */
@Composable
fun PicRing(share: Double, art: String?, name: String, modifier: Modifier = Modifier) =
    Around(share, 6f, 96f, GlimTheme.colors.accent, modifier.size(96.dp)) { ArtTile(art, letter = name, big = true) }

/** The course of a figure in a card, only to look at. */
@Composable
fun Spark(values: List<Double>, modifier: Modifier = Modifier) {
    val c = GlimTheme.colors
    val drawn = drawnTo(1f)
    Canvas(modifier.fillMaxWidth().height(56.dp)) {
        val low = values.min() * 0.96
        val span = (values.max() * 1.01 - low).takeIf { it != 0.0 } ?: 1.0
        val points = values.mapIndexed { i, v -> Offset(size.width * i / max(1, values.size - 1), (size.height * (1 - (v - low) / span)).toFloat()) }
        clipRect(right = size.width * drawn.value, top = -8.dp.toPx(), bottom = size.height) {
            val line = pathThrough(points, step = false)
            drawPath(areaUnder(line, points, size.height), c.accent.copy(alpha = 0.16f))
            drawPath(line, c.accent, style = Stroke(2.5.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
        }
        if (drawn.value == 1f) drawCircle(c.accent, 5.dp.toPx(), points.last())
    }
}

internal fun pathThrough(points: List<Offset>, step: Boolean) = Path().apply {
    points.forEachIndexed { i, p ->
        if (i == 0) {
            moveTo(p.x, p.y)
        } else {
            if (step) lineTo(p.x, points[i - 1].y)
            lineTo(p.x, p.y)
        }
    }
}

internal fun areaUnder(line: Path, points: List<Offset>, bottom: Float) = Path().apply {
    addPath(line)
    lineTo(points.last().x, bottom)
    lineTo(points.first().x, bottom)
    close()
}

/** Set where the page around a drawing is swiped sideways. A tap then picks a point, and only a held finger moves it. */
val LocalInStrip = compositionLocalOf { false }

/** Tells which of [count] places along the width lies under the finger. */
@Composable
fun Modifier.scrub(count: Int, onPick: (Int) -> Unit): Modifier {
    val strip = LocalInStrip.current
    val pick = rememberUpdatedState(onPick)
    return pointerInput(count, strip) {
        fun put(x: Float) = pick.value((x / size.width * (count - 1)).roundToInt().coerceIn(0, count - 1))
        if (!strip) {
            awaitEachGesture {
                val down = awaitFirstDown()
                put(down.position.x)
                horizontalDrag(down.id) {
                    it.consume()
                    put(it.position.x)
                }
            }
        } else {
            detectDragGesturesAfterLongPress(onDragStart = { put(it.x) }) { change, _ -> put(change.position.x) }
        }
    }.then(if (strip) Modifier.pointerInput(count) { detectTapGestures { pick.value((it.x / size.width * (count - 1)).roundToInt().coerceIn(0, count - 1)) } } else Modifier)
}

/** A place on a [Curve]: its value in cents, its label and what is read out there. */
class Point(val v: Long, val label: String, val say: String = label)

/** The lowest and the highest value a curve shows. One of steps or of nothing but a forecast stands on zero. */
internal fun endsOf(values: List<Long>, zero: Boolean): Pair<Double, Double> {
    val low = values.min().toDouble()
    val top = values.max().toDouble()
    return if (zero) min(0.0, low) to max(0.0, top) * 1.04 else low - abs(low) * 0.06 to top + abs(top) * 0.04
}

/** A line over time with one point under the finger. What lies after [now] is a forecast and drawn dashed. */
@Composable
fun Curve(points: List<Point>, at: Int, label: String, modifier: Modifier = Modifier, now: Int? = null, step: Boolean = false, onPick: (Int) -> Unit) {
    val c = GlimTheme.colors
    val measurer = rememberTextMeasurer()
    val zeroText = t("{sign}0", "sign" to currencySign())
    val zeroStyle = glimType(12.sp, GlimType.TRACKING_META, color = c.stoneTextMuted)
    val drawn = drawnTo(1f)
    val here = at.coerceIn(points.indices)
    val last = now ?: points.lastIndex
    Column(modifier.fillMaxWidth()) {
        Canvas(
            Modifier
                .fillMaxWidth()
                .height(160.dp)
                .semantics {
                    contentDescription = label
                    stateDescription = points[here].say
                    progressBarRangeInfo = ProgressBarRangeInfo(here.toFloat(), 0f..points.lastIndex.toFloat(), max(0, points.size - 2))
                    setProgress { onPick(stepped(it, here).coerceIn(points.indices)); true }
                }
                .scrub(points.size, onPick),
        ) {
            val (low, top) = endsOf(points.map { it.v }, step || now == 0)
            fun y(v: Double) = (size.height * (1 - (v - low) / (top - low).let { if (it == 0.0) 1.0 else it })).toFloat()
            val places = points.mapIndexed { i, p -> Offset(size.width * i / max(1, points.lastIndex), y(p.v.toDouble())) }
            val line = Stroke(2.5.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round)
            clipRect(right = size.width * drawn.value + 2.dp.toPx(), left = -2.dp.toPx(), top = -4.dp.toPx(), bottom = size.height + 4.dp.toPx()) {
                if (last > 0) {
                    val known = places.take(last + 1)
                    val path = pathThrough(known, step)
                    drawPath(areaUnder(path, known, size.height), c.accent.copy(alpha = 0.16f))
                    drawPath(path, c.accent, style = line)
                }
                if (last < points.lastIndex) {
                    val dashes = PathEffect.dashPathEffect(floatArrayOf(3.dp.toPx(), 5.dp.toPx()))
                    val own = last == 0
                    drawPath(pathThrough(places.drop(last), step), if (own) c.accent else c.stoneTextMuted, style = Stroke(if (own) line.width else 2.dp.toPx(), pathEffect = dashes))
                }
            }
            if (low < 0) {
                val zero = y(0.0)
                drawLine(c.stoneTextMuted, Offset(0f, zero), Offset(size.width, zero), 2.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 4.dp.toPx())))
                val said = measurer.measure(zeroText, zeroStyle)
                val corner = Offset(0f, zero - said.size.height / 2f)
                drawRect(c.stoneGround, corner, Size(said.size.width + 6.dp.toPx(), said.size.height.toFloat()))
                drawText(said, topLeft = corner)
            }
            val spot = places[here]
            drawLine(c.stoneTextMuted, Offset(spot.x, 0f), Offset(spot.x, size.height), 1.dp.toPx())
            drawCircle(c.stoneGround, 7.dp.toPx(), spot)
            drawCircle(c.accent, 4.dp.toPx(), spot)
        }
        Row(Modifier.fillMaxWidth().padding(top = GlimMetrics.space3).clearAndSetSemantics {}, horizontalArrangement = Arrangement.SpaceBetween) {
            GlimText(points.first().label, step = GlimTextStep.Meta, color = c.stoneTextMuted)
            GlimText(points.last().label, step = GlimTextStep.Meta, color = c.stoneTextMuted)
        }
    }
}

/** The digits one place of a figure passes on its way, the last of which stays, and whether they run downwards. */
internal class Run(val digits: List<Int>, val down: Boolean)

/** A whole turn when the figure appears, the shorter way round when it changes. */
internal fun runOf(from: Int?, to: Int, place: Int): Run {
    if (from == null) return Run(List(7 + place * 2) { (to + 100 - (6 + place * 2) + it) % 10 }, down = false)
    val up = (to - from + 10) % 10
    return if (up <= 5) Run(List(up + 1) { (from + it) % 10 }, down = false) else Run(List(11 - up) { (from - it + 10) % 10 }, down = true)
}

private val SETTLE = CubicBezierEasing(0.16f, 1f, 0.3f, 1f)

/** What a place of a figure showed last. */
private class Shown(var digit: Int?)

@Composable
private fun Digit(digit: Int, place: Int, fresh: Boolean, style: TextStyle, measurer: TextMeasurer) {
    val pace = GlimTheme.motion.pace
    val shown = remember { Shown(if (fresh) null else 0) }
    val run = remember(digit) { runOf(shown.digit, digit, place) }
    val at = remember(digit) { Animatable(if (pace.roll == 0) 1f else 0f) }
    LaunchedEffect(digit) {
        shown.digit = digit
        at.animateTo(1f, paced(pace.roll + place * pace.rollStep, SETTLE))
    }
    val faces = remember(style) { List(10) { measurer.measure(it.toString(), style) } }
    val (wide, high) = faces[0].size.let { it.width to it.height }
    val density = LocalDensity.current
    Canvas(with(density) { Modifier.size(wide.toDp(), high.toDp()) }.clipToBounds()) {
        val gone = at.value * run.digits.lastIndex
        for (i in max(0, gone.toInt() - 1)..min(run.digits.lastIndex, gone.toInt() + 1)) {
            val y = (i - gone) * high * if (run.down) -1 else 1
            drawText(faces[run.digits[i]], topLeft = Offset(0f, y))
        }
    }
}

/** A figure whose digits roll into place. */
@Composable
fun Rolling(text: String, style: TextStyle, modifier: Modifier = Modifier) {
    val measurer = rememberTextMeasurer()
    val figures = style.copy(fontFeatureSettings = "tnum")
    val begun = remember { booleanArrayOf(false) }
    Row(modifier.clearAndSetSemantics { contentDescription = text }) {
        var place = 0
        text.forEachIndexed { i, ch ->
            key(text.length - i, ch.isDigit()) {
                if (ch.isDigit()) Digit(ch.digitToInt(), place++, !begun[0], figures, measurer) else BasicText(ch.toString(), style = figures)
            }
        }
    }
    SideEffect { begun[0] = true }
}

/** The months before and after the one a page is about. Null where there is none. */
class MonthSteps(val name: String, val back: (() -> Unit)?, val next: (() -> Unit)?)

/** The one figure a page is there for. With [months] its label turns from month to month, and [hint] explains it. */
@Composable
fun Hero(label: String, value: String, modifier: Modifier = Modifier, months: MonthSteps? = null, tip: String? = null, hint: String? = null, size: TextUnit = 48.sp, onClick: (() -> Unit)? = null, content: @Composable ColumnScope.() -> Unit = {}) {
    val c = GlimTheme.colors
    Column(
        modifier.fillMaxWidth().then(if (onClick == null) Modifier else Modifier.tap(name = tip, onClick = onClick)).padding(start = 8.dp, end = 8.dp, top = 10.dp, bottom = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(GlimMetrics.space3),
    ) {
        if (months == null) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                GlimText(label, Modifier.weight(1f, fill = false), GlimTextStep.Section, GlimType.medium, c.stoneTextSub, TextAlign.Center)
                if (hint != null) Hint(hint)
            }
        } else {
            Row(Modifier.widthIn(max = 416.dp).fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                IconBtn(t("Previous month"), GlimGlyphs.back, size = 18.dp, enabled = months.back != null) { months.back?.invoke() }
                GlimText(label, Modifier.weight(1f), GlimTextStep.Section, GlimType.medium, c.stoneTextSub, TextAlign.Center)
                IconBtn(t("Next month"), GlimGlyphs.forward, size = 18.dp, enabled = months.next != null) { months.next?.invoke() }
            }
        }
        Fitted(value, size)
        content()
    }
}

/** The figure of a [Hero], which gets smaller where it is too long for the page. */
@Composable
private fun Fitted(value: String, size: TextUnit) = BoxWithConstraints(contentAlignment = Alignment.Center) {
    val style = glimType(size, -0.03f, GlimType.strong, GlimTheme.colors.stoneText)
    val measurer = rememberTextMeasurer()
    val room = constraints.maxWidth
    val scale = remember(value.length, room, style) { min(1f, room * 0.98f / measurer.measure(value.map { if (it.isDigit()) '0' else it }.joinToString(""), style.copy(fontFeatureSettings = "tnum")).size.width) }
    Rolling(value, if (scale == 1f) style else style.copy(fontSize = style.fontSize * scale))
}
