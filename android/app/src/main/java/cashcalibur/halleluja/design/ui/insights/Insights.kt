package cashcalibur.halleluja.design.ui.insights

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextAlign
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Insight
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Flow
import cashcalibur.halleluja.design.logic.Range
import cashcalibur.halleluja.design.logic.Reach
import cashcalibur.halleluja.design.logic.Spent
import cashcalibur.halleluja.design.logic.review
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SwipePage
import cashcalibur.halleluja.design.ui.Swipes
import cashcalibur.halleluja.design.ui.overview.DayLine
import cashcalibur.halleluja.design.ui.overview.DayPick
import cashcalibur.halleluja.design.ui.overview.MonthLine
import cashcalibur.halleluja.design.ui.overview.PeriodSelect
import cashcalibur.halleluja.design.ui.overview.Series
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimEmptyState
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimPictures
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme

/** Three ways to look at the same days, side by side on a strip. What belongs to the one in view follows below. */
@Composable
fun InsightsPage() {
    val session = App.session
    val view = session.view
    val month = shownDays().month
    val ki = App.books.data.ki
    Paged {
        val views = listOf(
            SwipePage(Insight.Spent.name, t("Spending")) { SpendTop() },
            SwipePage(Insight.Flow.name, t("Cash flow")) { FlowTop() },
            SwipePage(Insight.Course.name, t("Trend")) { CourseTop() },
        )
        Swipes(views, view.insight.name) { view.insight = Insight.valueOf(it) }
        if (month != null && ki.on && ki.review) {
            Halves({ PeriodSelect() }) { Btn(t("Explain this"), Glyphs.ki, wide = true) { session.open(Sheet.KiMonth(month)) } }
        } else {
            PeriodSelect()
        }
        when (view.insight) {
            Insight.Spent -> SpendCards()
            Insight.Flow -> FlowCards()
            Insight.Course -> CourseCards()
        }
    }
}

/** The days the page adds up. */
@Composable
internal fun shownDays(): Range = App.session.view.let { App.books.shown(it.shownRange, it.focus) }

/** The days up to the one under the finger, or all of [r] while that is the last. */
internal fun DayPick.upTo(r: Range): Range = if (isPartOf(r)) Range(Reach.Own, r.from, day) else r
internal fun DayPick.isPartOf(r: Range): Boolean = !r.isLong && at < last

/** Two controls side by side, each on half the width. */
@Composable
internal fun Halves(left: @Composable () -> Unit, right: @Composable () -> Unit) = Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(GlimMetrics.space4), Alignment.CenterVertically) {
    Box(Modifier.weight(1f)) { left() }
    Box(Modifier.weight(1f)) { right() }
}

/** The line below the figure of a page. */
@Composable
internal fun HeroLine(text: String) = Said(text, align = TextAlign.Center)

/** A quiet word on what is above it. */
@Composable
internal fun Aside(text: String, modifier: Modifier = Modifier) = GlimText(text, modifier, GlimTextStep.Subline, color = GlimTheme.colors.stoneTextMuted)

@Composable
internal fun Empty(text: String) = GlimEmptyState(text, Modifier.fillMaxWidth(), GlimPictures.empty, nested = true)

/** Days for a short stretch, months for a long one. [list] is what the days add up, and [of] what a month comes to. */
@Composable
internal fun SpendingLine(day: DayPick, list: List<Booking>, name: String, tint: Color? = null, limit: Long? = null, sign: Int = -1, of: (Range) -> Long) {
    val range = App.session.view.shownRange
    if (range.isLong) {
        MonthLine(listOf(Series(name, of = of)), tint, limit, t("Limit"))
    } else {
        DayLine(range, list, day.at, day.pick, sign, tint = tint, limit = limit.takeIf { range.month != null })
    }
}
