package cashcalibur.halleluja.design.ui.overview

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Expected
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Road
import cashcalibur.halleluja.design.logic.daysBetween
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.monthShort
import cashcalibur.halleluja.design.logic.shareOf
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.tinyDay
import cashcalibur.halleluja.design.logic.windowOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Picture
import cashcalibur.halleluja.design.ui.pace
import cashcalibur.halleluja.design.ui.paced
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimTheme

/** How far the coin has to be past a debit before that counts as done. */
private const val PAST = 0.004f

/** A debit beside the road, on the upper side and the lower one in turn. It hops once the coin [at] some share has passed it. */
@Composable
internal fun BoxScope.Stop(debit: Expected, i: Int, road: Road, scale: Float, days: Int, at: () -> Float) {
    val books = App.books
    val session = App.session
    val pace = GlimTheme.motion.pace
    val along = shareOf(daysBetween(Now.today, debit.day).coerceAtLeast(0), days)
    val passed by remember(along) { derivedStateOf { along < at() - PAST } }
    val hop = remember { Animatable(0f) }
    val ease = GlimTheme.motion.ease
    LaunchedEffect(passed) {
        if (passed) hop.animateTo(1f, paced(pace.pop, ease))
        hop.snapTo(0f)
    }
    val vague = books.isVague(debit)
    val day = books.dayOf(debit)
    val sum = "sum" to money(-debit.amount)
    val said = if (vague) t("{name}, {sum} in {month}", "name" to debit.name, sum, "month" to day) else t("{name}, {sum} on {day}", "name" to debit.name, sum, "day" to day)
    val above = i % 2 == 0
    val spot = road.spot(along)
    val words = @Composable {
        Column(Modifier.fading((pace.coin * 0.55f).toInt() + i * pace.popStep).alpha(if (passed) 0.55f else 1f), horizontalAlignment = Alignment.CenterHorizontally) {
            Words(euros(-debit.amount), 13, strong = true)
            Words(if (vague) monthShort(debit.day.take(7)) else tinyDay(debit.day), 12)
        }
    }
    val beside = 14.dp
    Column(
        Modifier
            .align(Alignment.TopStart)
            .at { width, height -> Offset(spot.x * scale - width / 2f, spot.y * scale + if (above) -beside.toPx() - height else beside.toPx()) }
            .tap(name = said) { session.open(books.windowOf(debit)) }
            .width(64.dp)
            .clearAndSetSemantics {},
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        if (above) words()
        Picture(
            books.artOf(debit),
            Modifier
                .popping((pace.coin * 0.45f).toInt() + i * pace.popStep)
                .graphicsLayer {
                    val up = if (hop.value < 0.4f) hop.value / 0.4f else (1 - hop.value) / 0.6f
                    translationY = -3 * pace.float.toPx() * up
                    scaleX = 1 + 0.08f * up
                    scaleY = scaleX
                }
                .hovering(i * 0.13f)
                .size(50.dp),
            debit.name,
        )
        if (!above) words()
    }
}

private val ARROW by lazy { PathParser().parsePathString("M10 3h8v28h7L14 45 3 31h7z").toPath() }
private val GLINT = Color(0xFFFFF3C4)

/** Where and when each of the glints at the end of the road shows, from the top left of its picture. */
private class Glint(val x: Float, val y: Float, val later: Float)

private val GLINTS = listOf(Glint(21f, 75f, 0f), Glint(89f, 99f, 0.32f), Glint(43f, 109f, 0.61f))

/** The day of the salary at the end of the road, or the end of the month while none is known. */
@Composable
internal fun BoxScope.RoadEnd(road: Road, scale: Float) {
    val books = App.books
    val session = App.session
    val c = GlimTheme.colors
    val pace = GlimTheme.motion.pace
    val payday = books.payday
    val said = if (books.paid) t("Payday, {sum} on {day}", "sum" to money(payday.amount), "day" to shortDay(payday.day)) else t("End of the month on {day}", "day" to shortDay(payday.day))
    val spot = road.spot(1f)
    val bob = rememberRound(1800, move = pace.bob.value > 0)
    val shine = rememberRound(2800)
    val late = (pace.coin * 0.9f).toInt()
    Column(
        Modifier
            .align(Alignment.TopStart)
            .at { _, height -> Offset(spot.x * scale - 42.dp.toPx(), spot.y * scale + 37.dp.toPx() - height) }
            .tap(name = said) { session.open(if (books.paid) books.windowOf(payday) else Sheet.Free) }
            .width(100.dp)
            .drawBehind { shadow() }
            .clearAndSetSemantics {},
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Words(if (books.paid) t("Payday") else t("Month end"), 15, Modifier.fading(late), strong = true)
        Words(tinyDay(payday.day), 12, Modifier.fading(late))
        Box(
            Modifier
                .fading(late)
                .padding(top = pace.bob + 4.dp)
                .graphicsLayer { translationY = (swing(bob.value) - 1) * pace.bob.toPx() }
                .size(28.dp, 48.dp)
                .drawBehind {
                    scale(size.width / 28, Offset.Zero) {
                        drawPath(ARROW, c.accent)
                        drawPath(ARROW, c.accent, style = Stroke(4f, join = StrokeJoin.Round))
                    }
                },
        )
        Picture(if (books.paid) books.artOf(payday) else "z-kalender", Modifier.popping((pace.coin * 0.8f).toInt()).size(88.dp), payday.name)
    }
    if (pace.float.value > 0) {
        Box(
            Modifier
                .align(Alignment.TopStart)
                .at { _, height -> Offset(spot.x * scale - 42.dp.toPx(), spot.y * scale + 37.dp.toPx() - height) }
                .size(100.dp, 176.dp)
                .drawBehind { for (glint in GLINTS) shine(glint, (shine.value - glint.later + 1) % 1) },
        )
    }
}

private fun DrawScope.shadow() = translate(16.dp.toPx(), size.height - 20.dp.toPx()) {
    val box = Size(58.dp.toPx(), 14.dp.toPx())
    val middle = Offset(box.width / 2, box.height / 2)
    rotate(-8f, middle) {
        scale(1f, box.height / box.width, middle) {
            drawCircle(Brush.radialGradient(0f to Color.Black.copy(alpha = 0.4f), 0.6f to Color.Black.copy(alpha = 0.3f), 1f to Color.Transparent, center = middle, radius = box.width * 0.6f), box.width * 0.6f, middle)
        }
    }
}

/** A star of four points that swells and turns for a moment near the end of its [round]. */
private fun DrawScope.shine(glint: Glint, round: Float) {
    if (round < 0.6f) return
    val high = if (round < 0.75f) (round - 0.6f) / 0.15f else (1 - round) / 0.25f
    val half = 9.dp.toPx() * high
    val at = Offset(glint.x.dp.toPx(), glint.y.dp.toPx())
    val star = Path().apply {
        moveTo(at.x, at.y - half)
        for ((x, y) in listOf(0.2f to -0.2f, 1f to 0f, 0.2f to 0.2f, 0f to 1f, -0.2f to 0.2f, -1f to 0f, -0.2f to -0.2f)) lineTo(at.x + x * half, at.y + y * half)
        close()
    }
    rotate(60 * high, at) { drawPath(star, GLINT, high) }
}
