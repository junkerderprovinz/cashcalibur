package cashcalibur.halleluja.design.ui.overview

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.toCategory
import cashcalibur.halleluja.design.logic.Leads
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Sector
import cashcalibur.halleluja.design.logic.Wedge
import cashcalibur.halleluja.design.logic.anglesOf
import cashcalibur.halleluja.design.logic.arcs
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.freeArc
import cashcalibur.halleluja.design.logic.monthRange
import cashcalibur.halleluja.design.logic.sectorAt
import cashcalibur.halleluja.design.logic.sectorsOf
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Aside
import cashcalibur.halleluja.design.ui.Picture
import cashcalibur.halleluja.design.ui.Rolling
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.pace
import cashcalibur.halleluja.design.ui.paced
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.ui.tintOf
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

// The plane the circle is drawn on.
private const val WIDTH = 380f
private const val HEIGHT = 340f
private const val RADIUS = 100f
private const val LINE = 24f
private const val ROUND = 2 * PI.toFloat() * RADIUS
private val GROWING = CubicBezierEasing(0.2f, 0.8f, 0.2f, 1f)

/** The month as a circle: what is still free, what goes off soon and where the rest went. */
@Composable
internal fun CircleHead() = HeadFrame {
    val session = App.session
    val books = App.books
    val arcs = remember(books) { books.arcs }
    val sectors = remember(arcs) { sectorsOf(arcs.map { it.sum }) }
    val angles = remember(sectors) { anglesOf(sectors) }
    var picked: String? by rememberSaveable { mutableStateOf(null) }
    val here = arcs.find { it.name == picked }
    val pick = { arc: Wedge -> picked = if (arc.name == picked) null else arc.name }
    BoxWithConstraints(Modifier.widthIn(max = 440.dp).fillMaxWidth().aspectRatio(WIDTH / HEIGHT)) {
        val scale = maxWidth / WIDTH.dp
        Round(arcs, sectors, here, pick)
        arcs.forEachIndexed { i, arc ->
            val x = maxWidth / 2 + (sin(angles[i]) * 146 * scale).dp
            val y = maxHeight / 2 - (cos(angles[i]) * 142 * scale).dp
            Spot(arc, i, arc == here, min(52.dp, maxWidth * 0.14f), Modifier.at { width, height -> Offset(x.toPx() - width / 2f, y.toPx() - height / 2f) }) { pick(arc) }
        }
        Middle(here ?: books.freeArc) { session.follow(it) }
    }
    val free = books.free
    val owed = t("{sum} is still to be debited, and that is already taken off.", "sum" to euros(free.owed))
    val perDay = "sum" to euros(free.perDay)
    val each = if (books.paid) t("That's {sum} a day until payday.", perDay) else t("That's {sum} a day until the end of the month.", perDay)
    Said(if (free.left < 0) owed else "$each $owed", Modifier.padding(horizontal = 8.dp), TextAlign.Center)
    Aside(t("{tap} a part to see what is behind it.", "tap" to t("Tap")), Modifier.padding(top = 8.dp), TextAlign.Center)
}

private fun Session.follow(arc: Wedge) {
    val month = monthRange(Now.month)
    when (arc.leads) {
        Leads.Free -> open(Sheet.Free)
        Leads.Category -> toCategory(arc.category, month)
        Leads.Month -> {
            view.range = month
            view.focus = null
            view.go(Page.Insights)
        }
    }
}

@Composable
private fun Round(arcs: List<Wedge>, sectors: List<Sector>, here: Wedge?, onPick: (Wedge) -> Unit) {
    val c = GlimTheme.colors
    val pace = GlimTheme.motion.pace
    val tints: List<Color> = arcs.map { arc -> if (arc.isFree) c.statusOkSolid else arc.hue?.let { tintOf(it) } ?: c.stoneTextMuted }
    // One clock for all, on which each arc begins a little after the one before.
    val step = pace.popStep * 0.6f
    val whole = pace.draw + step * arcs.size
    val clock = remember { Animatable(if (pace.draw == 0) whole else 0f) }
    LaunchedEffect(whole) { clock.animateTo(whole, paced(whole.toInt(), LinearEasing)) }
    val pick by rememberUpdatedState(onPick)
    val touch = Modifier.pointerInput(arcs, sectors) {
        detectTapGestures {
            val scale = size.width / WIDTH
            val x = it.x / scale - WIDTH / 2
            val y = it.y / scale - HEIGHT / 2
            if (sectors.isNotEmpty() && abs(hypot(x, y) - RADIUS) < LINE) pick(arcs[sectorAt(sectors, x, y)])
        }
    }
    Canvas(Modifier.fillMaxSize().then(touch)) {
        val scale = size.width / WIDTH
        val corner = Offset((WIDTH / 2 - RADIUS) * scale, (HEIGHT / 2 - RADIUS) * scale)
        val box = Size(RADIUS * 2 * scale, RADIUS * 2 * scale)
        drawArc(c.stoneSurface2, 0f, 360f, false, corner, box, style = Stroke(LINE * scale))
        for (i in arcs.indices) {
            val grown = if (pace.draw == 0) 1f else GROWING.transform(((clock.value - i * step) / pace.draw).coerceIn(0f, 1f))
            val sweep = (sectors[i].length * ROUND - 3).coerceAtLeast(1.5f) / ROUND * 360 * grown
            val start = (sectors[i].start * ROUND + 1.5f) / ROUND * 360 - 90
            drawArc(tints[i], start, sweep, false, corner, box, if (here == null || here == arcs[i]) 1f else 0.28f, Stroke((if (arcs[i].isFree) 30f else LINE) * scale))
        }
    }
}

@Composable
private fun Spot(arc: Wedge, i: Int, on: Boolean, size: Dp, modifier: Modifier, onClick: () -> Unit) {
    val c = GlimTheme.colors
    val pace = GlimTheme.motion.pace
    Box(
        modifier
            .sizeIn(minWidth = 44.dp, minHeight = 44.dp)
            .tap(name = "${arc.name}, ${euros(arc.sum)}", onClick = onClick)
            .semantics { selected = on }
            .popping((pace.draw * 0.35f + i * pace.popStep * 0.7f).toInt()),
        contentAlignment = Alignment.Center,
    ) {
        Picture(arc.art, Modifier.glimSurface(if (on) c.accent else Color.Transparent, glimOutline(size.value)).hovering(i * 0.1f).size(size), arc.name)
    }
}

/** What the picked part comes to, in the middle of the circle. */
@Composable
private fun BoxScope.Middle(arc: Wedge, onFollow: (Wedge) -> Unit) {
    val c = GlimTheme.colors
    val books = App.books
    val short = arc.sum < 0
    val line = if (arc.leads == Leads.Free) t("until {day}", "day" to shortDay(books.payday.day)) else t("spent")
    val label = if (short) t("You're short by") else arc.name
    val sum = euros(abs(arc.sum))
    val tip = if (arc.isFree) t("What the free amount is made of") else t("View {name}", "name" to arc.name)
    Column(
        Modifier
            .align(Alignment.Center)
            .fillMaxWidth(0.45f)
            .fillMaxHeight(0.5f)
            .tap(name = "$label, $sum, $line. $tip") { onFollow(arc) }
            .clearAndSetSemantics {},
        Arrangement.Center,
        Alignment.CenterHorizontally,
    ) {
        Words(label, 14, Modifier.fillMaxWidth(0.8f))
        Rolling(sum, glimType(if (sum.length > 8) 28.sp else 36.sp, -0.03f, GlimType.strong, c.stoneText))
        Words(line, 13, color = c.stoneTextMuted)
    }
}
