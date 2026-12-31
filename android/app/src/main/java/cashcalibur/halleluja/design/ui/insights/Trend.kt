package cashcalibur.halleluja.design.ui.insights

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.toCategory
import cashcalibur.halleluja.design.logic.Change
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Range
import cashcalibur.halleluja.design.logic.Reach
import cashcalibur.halleluja.design.logic.average
import cashcalibur.halleluja.design.logic.changes
import cashcalibur.halleluja.design.logic.course
import cashcalibur.halleluja.design.logic.courseLine
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.extremes
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.nth
import cashcalibur.halleluja.design.logic.ordinary
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.spentAll
import cashcalibur.halleluja.design.logic.whenOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.Hero
import cashcalibur.halleluja.design.ui.HeroLine
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.drawnTo
import cashcalibur.halleluja.design.ui.overview.DayLine
import cashcalibur.halleluja.design.ui.overview.MonthLine
import cashcalibur.halleluja.design.ui.overview.Series
import cashcalibur.halleluja.design.ui.overview.monthSteps
import cashcalibur.halleluja.design.ui.overview.rememberDay
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.ui.tintAt
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import kotlin.math.abs

@Composable
internal fun CourseTop() {
    val range = App.session.view.shownRange
    if (range.isLong) CourseLong(range) else CourseDays(range)
}

@Composable
internal fun CourseCards() {
    val view = App.session.view
    val shown = shownDays()
    Changes(shown)
    if (view.shownRange.isLong && view.focus == null) MonthGrid(view.shownRange) else key(shown) { DayGrid(shown) }
}

/** The days of a short stretch against an ordinary month. */
@Composable
private fun CourseDays(range: Range) {
    val session = App.session
    val books = App.books
    val spent = remember(books, range) { books.course(range) }
    val usual = remember(books, range) { range.month?.let(books::ordinary)?.ifEmpty { null } }
    val day = rememberDay(range)
    val whole = day.at == day.last && !range.running
    Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space5)) {
        val label = if (whole) t("Spent {when}", "when" to whenOf(range)) else t("Spent up to {day}", "day" to shortDay(day.day))
        Hero(label, money(spent[day.at]), months = monthSteps(range, session)) { HeroLine(courseLine(spent[day.at], usual?.get(day.at), day.at + 1, whole)) }
        DayLine(range, remember(books, range) { books.spending(books.bookingsIn(range)) }, day.at, day.pick, usual = usual)
    }
}

/** The months of a long stretch against their average. */
@Composable
private fun CourseLong(range: Range) {
    val books = App.books
    val picked = App.session.view.focus != null
    val shown = shownDays()
    val average = remember(books, range) { books.average(range) }
    val full = remember(books, shown) { books.spentAll(shown) }
    Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space5)) {
        val label = if (picked) t("Spent {when}", "when" to whenOf(shown)) else t("Monthly average, {range}", "range" to nameOf(range))
        Hero(label, money(if (picked) full else average)) {
            val amount = "amount" to euros(abs(full - average))
            HeroLine(if (!picked) remember(books, range) { books.extremes(range) } else if (full > average) t("{amount} more than average", amount) else t("{amount} less than average", amount))
        }
        MonthLine(listOf(Series(t("Spending"), of = books::spentAll)), limit = average, limitName = t("Average"))
    }
}

/** What went up and what went down, from a line in the middle. */
@Composable
private fun Changes(range: Range) {
    val books = App.books
    val list = remember(books, range) { books.changes(range).take(6) }
    if (list.isEmpty() && (range.month == null || books.finished.isEmpty())) return
    val hint = when {
        range.running -> t("Compared with what you usually spend by the {day}.", "day" to nth(Now.today.substring(8).toInt()))
        range.month != null -> t("Compared with an ordinary month.")
        range.reach == Reach.Twelve -> t("Compared with the year before, per month.")
        range.reach == Reach.Six -> t("Compared with the 6 months before, per month.")
        else -> t("Compared with the time before, per month.")
    }
    Card(if (range.month != null) t("More or less than usual") else t("More or less than before"), hint, place = 2) {
        if (list.isEmpty()) Empty(t("Everything as usual."))
        val top = list.maxOfOrNull { abs(it.more) } ?: 0
        Rows { for (change in list) ChangeRow(change, abs(change.more).toFloat() / top, range) }
    }
}

@Composable
private fun ChangeRow(change: Change, share: Float, range: Range) {
    val session = App.session
    Row(
        Modifier.fillMaxWidth().heightIn(min = App.look.density.row.dp).tap { session.toCategory(change.name, range) }.padding(vertical = GlimMetrics.space3),
        Arrangement.spacedBy(GlimMetrics.space6),
        Alignment.CenterVertically,
    ) {
        CategoryTile(change.name)
        Column(Modifier.weight(1f)) {
            val amount = "amount" to euros(abs(change.more))
            Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space5)) {
                GlimText(named(change.name), Modifier.weight(1f), weight = GlimType.medium)
                Figure(if (change.more > 0) t("{amount} more", amount) else t("{amount} less", amount))
            }
            Diverging(share, change.more > 0)
        }
    }
}

/** A bar that runs from the middle, to the end for more and to the start for less. */
@Composable
private fun Diverging(share: Float, more: Boolean) {
    val middle = GlimTheme.colors.stoneTextMuted
    val tint = tintAt(if (more) 0 else 4, App.look)
    val drawn = drawnTo(share)
    Canvas(Modifier.fillMaxWidth().padding(top = 5.dp).height(10.dp)) {
        val half = size.width / 2
        val line = 1.dp.toPx()
        val out = 3.dp.toPx()
        drawRect(middle, Offset(half, -out), Size(line, size.height + out * 2))
        val long = (half - line) * drawn.value
        val round = CornerRadius(4.dp.toPx())
        val bar = Path().apply {
            if (more) addRoundRect(RoundRect(half + line, 0f, half + line + long, size.height, topRightCornerRadius = round, bottomRightCornerRadius = round))
            else addRoundRect(RoundRect(half - long, 0f, half, size.height, topLeftCornerRadius = round, bottomLeftCornerRadius = round))
        }
        drawPath(bar, tint)
    }
}
