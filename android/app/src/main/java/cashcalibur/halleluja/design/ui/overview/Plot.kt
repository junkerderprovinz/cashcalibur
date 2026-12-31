package cashcalibur.halleluja.design.ui.overview

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.logic.stepped
import cashcalibur.halleluja.design.ui.areaUnder
import cashcalibur.halleluja.design.ui.drawnTo
import cashcalibur.halleluja.design.ui.pathThrough
import cashcalibur.halleluja.design.ui.scrub
import io.github.junkerderprovinz.glimstone.GlimColors
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimType

/** A line of a [Plot] in cents, dashed from the place [open] on. A [thin] one is only there to compare with. */
internal class Line(val values: List<Long>, val color: Color, val open: Int = values.lastIndex, val thin: Boolean = false)

/** The course of one or more figures over [count] places, of which a finger picks one. What is [said] of it is read out. The [limit] goes past both ends by [reach]. */
@Composable
internal fun Plot(
    lines: List<Line>,
    count: Int,
    top: Double,
    at: Int?,
    label: String,
    said: String,
    knob: Dp,
    modifier: Modifier = Modifier,
    last: Int = count - 1,
    shade: Float? = null,
    dots: Boolean = false,
    limit: Pair<Long, String>? = null,
    reach: Dp = 0.dp,
    onPick: (Int) -> Unit,
) {
    val c = GlimTheme.colors
    val measurer = rememberTextMeasurer()
    val drawn = drawnTo(1f)
    fun pick(i: Int) = onPick(i.coerceIn(0, last))
    Canvas(
        modifier
            .fillMaxWidth()
            .height(160.dp)
            .semantics {
                contentDescription = label
                stateDescription = said
                progressBarRangeInfo = ProgressBarRangeInfo((at ?: last).toFloat(), 0f..last.coerceAtLeast(1).toFloat(), (last - 1).coerceAtLeast(0))
                setProgress { pick(stepped(it, at ?: last)); true }
            }
            .scrub(count, ::pick),
    ) {
        fun spot(i: Int, v: Long) = Offset(if (count > 1) size.width * i / (count - 1) else size.width / 2, (size.height * (1 - v.coerceAtLeast(0) / top)).toFloat())
        val room = knob.toPx()
        clipRect(-room, -room, size.width * drawn.value + if (drawn.value == 1f) room else 0f, size.height + room) {
            for (line in lines) draw(line, line.values.mapIndexed(::spot), shade)
        }
        if (drawn.value < 1f) return@Canvas
        if (limit != null) limitAt(spot(0, limit.first).y, limit.second, reach.toPx(), c, measurer)
        if (dots) for (line in lines) line.values.forEachIndexed { i, v -> drawCircle(line.color, 3.5.dp.toPx(), spot(i, v)) }
        if (at != null) {
            val x = spot(at, 0).x
            drawLine(c.stoneTextMuted, Offset(x, 0f), Offset(x, size.height), 1.dp.toPx())
            for (line in lines) {
                if (line.thin) continue
                drawCircle(c.stoneGround, knob.toPx() / 2, spot(at, line.values[at]))
                drawCircle(line.color, knob.toPx() / 2 - 3.dp.toPx(), spot(at, line.values[at]))
            }
        }
    }
}

private fun DrawScope.draw(line: Line, spots: List<Offset>, shade: Float?) {
    val dashes = PathEffect.dashPathEffect(floatArrayOf(3.dp.toPx(), 5.dp.toPx()))
    if (line.thin) {
        drawPath(pathThrough(spots, step = false), line.color, style = Stroke(2.dp.toPx(), pathEffect = dashes))
        return
    }
    val wide = 2.5.dp.toPx()
    if (shade != null) drawPath(areaUnder(pathThrough(spots, step = false), spots, size.height), line.color.copy(alpha = shade))
    val open = line.open.coerceAtLeast(0)
    drawPath(pathThrough(spots.take(open + 1), step = false), line.color, style = Stroke(wide, cap = StrokeCap.Round, join = StrokeJoin.Round))
    if (open < spots.lastIndex) drawPath(pathThrough(spots.drop(open), step = false), line.color, style = Stroke(wide, join = StrokeJoin.Round, pathEffect = dashes))
}

private fun DrawScope.limitAt(y: Float, text: String, reach: Float, c: GlimColors, measurer: TextMeasurer) {
    drawLine(c.stoneTextMuted, Offset(-reach, y), Offset(size.width + reach, y), 2.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 4.dp.toPx())))
    val said = measurer.measure(text, glimType(12.sp, GlimType.TRACKING_META, GlimType.medium, c.stoneTextSub))
    val side = 4.dp.toPx()
    val corner = Offset(-reach, y - said.size.height - 3.dp.toPx())
    drawRoundRect(c.stoneGround, corner, Size(said.size.width + side * 2, said.size.height.toFloat()), CornerRadius(side))
    drawText(said, topLeft = corner + Offset(side, 0f))
}

/** Says which line of a drawing is which. */
@Composable
internal fun LineKey(name: String, color: Color, dashed: Boolean = false) = Row(horizontalArrangement = Arrangement.spacedBy(7.dp), verticalAlignment = Alignment.CenterVertically) {
    if (dashed) {
        Box(
            Modifier.width(18.dp).height(2.dp).drawBehind {
                drawLine(color, center.copy(x = 0f), center.copy(x = size.width), size.height, pathEffect = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 3.dp.toPx())))
            },
        )
    } else {
        Box(Modifier.size(10.dp).background(color, RoundedCornerShape(3.dp)))
    }
    Words(name, 13)
}
