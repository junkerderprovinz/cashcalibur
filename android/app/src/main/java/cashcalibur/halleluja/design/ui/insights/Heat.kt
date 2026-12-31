package cashcalibur.halleluja.design.ui.insights

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Range
import cashcalibur.halleluja.design.logic.Spent
import cashcalibur.halleluja.design.logic.byDay
import cashcalibur.halleluja.design.logic.dayShade
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.leadOf
import cashcalibur.halleluja.design.logic.longDay
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.monthShade
import cashcalibur.halleluja.design.logic.monthShort
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.spentAll
import cashcalibur.halleluja.design.logic.weekdays
import cashcalibur.halleluja.design.logic.whenOf
import cashcalibur.halleluja.design.logic.within
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.BookingRow
import cashcalibur.halleluja.design.ui.Cap
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.PickGrid
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.nested
import kotlin.math.max

private val GAP = 4.dp

/** The ground of a day or a month: the stronger the colour, the more was spent. */
@Composable
private fun shade(level: Int): Color {
    val c = GlimTheme.colors
    return when (level) {
        0 -> c.stoneSurface2
        4 -> c.accent
        else -> c.accent.copy(alpha = 0.18f * level - 0.02f).compositeOver(c.stoneSurface)
    }
}

@Composable
private fun inkOn(level: Int): Color = GlimTheme.colors.let { if (level == 4) it.accentContrast else it.stoneText }

/** Every day as a square under its day of the week, and what the picked one was spent on. */
@Composable
internal fun DayGrid(range: Range) = Card(t("Your days"), t("The stronger the colour, the more you spent that day. Contracts don't count here."), place = 3) {
    val books = App.books
    val days = remember(books, range) { books.byDay(range) }
    val top = days.maxOf { it.sum }
    var at by rememberSaveable { mutableIntStateOf(days.indexOfFirst { it.sum == top }) }
    val label = t("Days {when}", "when" to whenOf(range))
    Column(Modifier.semantics { contentDescription = label; isTraversalGroup = true }, Arrangement.spacedBy(GAP)) {
        Row(Modifier.clearAndSetSemantics {}, Arrangement.spacedBy(GAP)) {
            for (name in weekdays) GlimText(name, Modifier.weight(1f), GlimTextStep.Meta, color = GlimTheme.colors.stoneTextMuted, textAlign = TextAlign.Center)
        }
        val cells = List(leadOf(range.from)) { null } + days.indices
        for (week in cells.chunked(7)) {
            Row(horizontalArrangement = Arrangement.spacedBy(GAP)) {
                for (i in week) if (i == null) Spacer(Modifier.weight(1f)) else DaySquare(days[i], dayShade(days[i].sum, top), i == at, Modifier.weight(1f)) { at = i }
                repeat(7 - week.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
    val here = days[at]
    Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }.padding(top = GlimMetrics.space8, bottom = GlimMetrics.space2)) {
        GlimText(longDay(here.day), Modifier.weight(1f), weight = GlimType.medium)
        Figure(money(here.sum), weight = GlimType.strong)
    }
    if (here.list.isEmpty()) GlimText(t("You spent nothing that day."), color = GlimTheme.colors.stoneTextSub)
    Rows { for (b in here.list) BookingRow(b) }
}

@Composable
private fun DaySquare(day: Spent, level: Int, on: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val c = GlimTheme.colors
    val shape = glimOutline(c.shape.nested)
    val ahead = day.day > Now.today
    Box(
        modifier
            .height(44.dp)
            .alpha(if (ahead) 0.38f else 1f)
            .tap(!ahead, name = "${shortDay(day.day)}, ${euros(day.sum)}", onClick = onClick)
            .semantics { selected = on }
            .then(if (on) Modifier.border(2.dp, c.stoneText, shape) else Modifier)
            .glimSurface(shade(level), shape),
        contentAlignment = Alignment.Center,
    ) { Figure(day.day.substring(8).toInt().toString(), Modifier.clearAndSetSemantics {}, 13.sp, color = inkOn(level)) }
}

/** The same for a long stretch. A month leads to its days. */
@Composable
internal fun MonthGrid(range: Range) = Card(t("Your months"), t("The stronger the colour, the more you spent. {tap} a month to see its days.", "tap" to t("Tap")), place = 3) {
    val view = App.session.view
    val books = App.books
    val sums = remember(books, range) { books.monthsOf(range).associateWith { books.spentAll(range.within(it)) } }
    val (low, top) = sums.values.min() to sums.values.max()
    sums.keys.groupBy { it.take(4) }.entries.forEachIndexed { i, (year, months) ->
        if (i > 0) Spacer(Modifier.height(GlimMetrics.space5))
        Cap(year)
        PickGrid(Modifier.padding(top = GlimMetrics.space3), columns = 4, gap = GAP) {
            for (month in months) MonthSquare(month, sums.getValue(month), monthShade(sums.getValue(month), low, top)) { view.focus = month }
        }
    }
}

@Composable
private fun MonthSquare(month: String, sum: Long, level: Int, onClick: () -> Unit) = Column(
    Modifier
        .heightIn(min = 56.dp)
        .tap(name = "${monthName(month)}, ${euros(sum)}", onClick = onClick)
        .glimSurface(shade(level), glimOutline(GlimTheme.colors.shape.nested)),
    Arrangement.Center,
    Alignment.CenterHorizontally,
) {
    GlimText(monthShort(month), Modifier.clearAndSetSemantics {}, GlimTextStep.Subline, GlimType.medium, inkOn(level))
    Figure(euros(sum), Modifier.clearAndSetSemantics {}, 12.sp, color = inkOn(level))
}
