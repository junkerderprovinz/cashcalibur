package cashcalibur.halleluja.design.ui.overview

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.logic.Range
import cashcalibur.halleluja.design.logic.Tick
import cashcalibur.halleluja.design.logic.course
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.lastClosed
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.ticks
import cashcalibur.halleluja.design.logic.tinyDay
import cashcalibur.halleluja.design.logic.topOf
import cashcalibur.halleluja.design.logic.valuesOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Aside
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Tinted
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import kotlin.math.roundToInt

/** One line of a [MonthLine]: what [of] comes to in a month. */
class Series(val name: String, val quiet: Boolean = false, val of: (Range) -> Long)

/** Months as a line, of which the point picks one. The running month is dashed because it is not over. */
@Composable
fun MonthLine(series: List<Series>, tint: Color? = null, limit: Long? = null, limitName: String? = null) = Tinted(tint) {
    val c = GlimTheme.colors
    val view = App.session.view
    val books = App.books
    val range = view.shownRange
    val months = books.monthsOf(range)
    val values = remember(books, range, series.map { it.name }) { series.map { books.valuesOf(range, it.of) } }
    val at = months.indexOf(view.focus).takeIf { it >= 0 }
    val colors = series.map { if (it.quiet) c.stoneText else c.accent }
    val said = if (at == null) t("Whole period") else "${monthName(months[at])}, ${series.indices.joinToString(", ") { "${euros(values[it][at])} ${series[it].name}" }}"
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
        Column(Modifier.padding(start = 18.dp, end = 18.dp, top = 6.dp)) {
            Plot(
                values.mapIndexed { i, it -> Line(it, colors[i], lastClosed(months)) },
                months.size,
                topOf(values, limit) * 1.08,
                at,
                t("Month"),
                said,
                knob = 18.dp,
                shade = if (series.size == 1) 0.14f else null,
                dots = months.size <= 12,
                limit = limit?.let { it to listOfNotNull(limitName, euros(it)).joinToString(" ") },
                reach = 18.dp,
            ) { view.focus = months[it] }
            Ticks(ticks(months, at), months.size, at)
        }
        if (series.size > 1) KeyRow { series.forEachIndexed { i, it -> LineKey(it.name, colors[i]) } }
        if (at == null) {
            Aside(t("{tap} the line to look at a month.", "tap" to t("Tap")), align = TextAlign.Center)
        } else {
            Btn(t("Whole period"), GlimGlyphs.undo, wide = true) { view.focus = null }
        }
    }
}

@Composable
private fun KeyRow(content: @Composable () -> Unit) =
    Row(Modifier.fillMaxWidth().clearAndSetSemantics {}, Arrangement.spacedBy(20.dp, Alignment.CenterHorizontally)) { content() }

/** The names of some months, each below its place on the line. */
@Composable
private fun Ticks(ticks: List<Tick>, count: Int, at: Int?) {
    val c = GlimTheme.colors
    Layout(
        {
            for (tick in ticks) {
                val on = tick.at == at
                Box(if (on) Modifier.glimSurface(c.accent, glimOutline(c.shape.pill)).padding(horizontal = 5.dp, vertical = 3.dp) else Modifier.padding(vertical = 3.dp)) {
                    Words(tick.label, 12, strong = on, color = if (on) c.accentContrast else c.stoneTextSub)
                }
            }
        },
        Modifier.fillMaxWidth().padding(top = 10.dp).clearAndSetSemantics {},
    ) { items, constraints ->
        val placed = items.map { it.measure(Constraints()) }
        layout(constraints.maxWidth, placed.maxOfOrNull { it.height } ?: 0) {
            placed.forEachIndexed { i, name ->
                val x = if (count > 1) constraints.maxWidth * ticks[i].at / (count - 1f) else constraints.maxWidth / 2f
                name.place((x - name.width / 2f).roundToInt(), 0)
            }
        }
    }
}

/** The days of a short stretch, adding up, against what is [usual] by then. */
@Composable
fun DayLine(range: Range, list: List<Booking>, at: Int, onPick: (Int) -> Unit, sign: Int = -1, usual: List<Long>? = null, tint: Color? = null, limit: Long? = null) = Tinted(tint) {
    val c = GlimTheme.colors
    val books = App.books
    val mine = remember(books, range, list, sign) { books.course(range, list, sign) }
    val days = range.days
    if (mine.isEmpty()) return@Tinted
    val here = at.coerceIn(mine.indices)
    val said = listOfNotNull(shortDay(days[here]), euros(mine[here]), usual?.getOrNull(here)?.let { t("usually {sum}", "sum" to euros(it)) }).joinToString(", ")
    fun end(day: String) = if (range.month != null) shortDay(day) else tinyDay(day)
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
        Column(Modifier.padding(horizontal = 4.dp), Arrangement.spacedBy(6.dp)) {
            Plot(
                listOfNotNull(usual?.takeIf { it.isNotEmpty() }?.let { Line(it, c.stoneTextMuted, thin = true) }, Line(mine, c.accent)),
                days.size,
                topOf(listOfNotNull(mine, usual), limit) * 1.06,
                here,
                t("Day"),
                said,
                knob = 14.dp,
                last = mine.lastIndex,
                shade = 0.16f,
                limit = limit?.let { it to "${t("Limit")} ${euros(it)}" },
                onPick = onPick,
            )
            Row(Modifier.fillMaxWidth().clearAndSetSemantics {}, Arrangement.SpaceBetween) {
                Words(end(days.first()), 12, color = c.stoneTextMuted)
                Words(end(days.last()), 12, color = c.stoneTextMuted)
            }
        }
        if (usual != null) {
            KeyRow {
                LineKey(nameOf(range), c.accent)
                LineKey(t("Usual"), c.stoneTextMuted, dashed = true)
            }
        }
    }
}
