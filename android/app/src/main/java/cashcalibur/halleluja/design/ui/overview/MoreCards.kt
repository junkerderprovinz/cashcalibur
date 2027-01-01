package cashcalibur.halleluja.design.ui.overview

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Goal
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.toCategory
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.bestDepot
import cashcalibur.halleluja.design.logic.coverOf
import cashcalibur.halleluja.design.logic.daysBetween
import cashcalibur.halleluja.design.logic.deadlines
import cashcalibur.halleluja.design.logic.debts
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.farDay
import cashcalibur.halleluja.design.logic.farMonth
import cashcalibur.halleluja.design.logic.inside
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.monthRange
import cashcalibur.halleluja.design.logic.monthSoFar
import cashcalibur.halleluja.design.logic.monthToShow
import cashcalibur.halleluja.design.logic.nextPayout
import cashcalibur.halleluja.design.logic.ownTarget
import cashcalibur.halleluja.design.logic.paidOut
import cashcalibur.halleluja.design.logic.relativeDay
import cashcalibur.halleluja.design.logic.yearToShow
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Aside
import cashcalibur.halleluja.design.ui.Bar
import cashcalibur.halleluja.design.ui.BookingRow
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.PicRing
import cashcalibur.halleluja.design.ui.Picture
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.contracts.LoanRow
import cashcalibur.halleluja.design.ui.insights.ProjectRow
import cashcalibur.halleluja.design.ui.pace
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.ui.tintAt
import cashcalibur.halleluja.design.ui.tintOf
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimPictures
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType

@Composable
internal fun ReviewCard() = Card(t("Review"), place = 6) {
    val month = App.books.monthToShow
    Look(coverOf(month), t("Your {month}", "month" to monthName(month)), t("What stood out, and what is coming up"), month)
    Look("p-feuerwerk", t("Your year {year}", "year" to App.books.yearToShow), t("What cost a lot, where you often went and what was left"))
}

/** Leads to the review of a [month], or of the year without one. */
@Composable
private fun Look(art: String, name: String, sub: String, month: String? = null) {
    val session = App.session
    val c = GlimTheme.colors
    Row(
        Modifier.fillMaxWidth().tap { session.view.go(Page.Review, month) },
        Arrangement.spacedBy(GlimMetrics.space6),
        Alignment.CenterVertically,
    ) {
        Box(Modifier.size(88.dp)) {
            Picture(art, Modifier.hovering(ms = 5200).size(88.dp))
            if (GlimTheme.motion.pace.float.value > 0) {
                Burst(0, 0f, Modifier.offset((-4).dp, (-6).dp))
                Burst(2, 0.31f, Modifier.align(Alignment.TopEnd).offset(6.dp, 4.dp))
                Burst(4, 0.58f, Modifier.align(Alignment.BottomStart).offset(20.dp, 4.dp))
            }
        }
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            GlimText(name, weight = GlimType.strong)
            GlimText(sub, step = GlimTextStep.Subline, color = c.stoneTextSub)
        }
        GlimGlyph(GlimGlyphs.forward, size = 14.dp, color = c.stoneTextMuted)
    }
}

/** The sparks of a burst, around its middle in a box of 34. */
private val SPARKS = listOf(17f to 3f, 31f to 17f, 17f to 31f, 3f to 17f, 7.2f to 7.2f, 26.8f to 7.2f, 26.8f to 26.8f, 7.2f to 26.8f)

/** A small rocket that goes off again and again, a share of its round [later] than the first. */
@Composable
private fun Burst(hue: Int, later: Float, modifier: Modifier) {
    val color = tintAt(hue, App.look)
    val round = rememberRound(2600)
    Box(
        modifier.size(34.dp).drawBehind {
            val at = 1 - (1 - (round.value - later + 1) % 1).let { it * it }
            val wide = 0.1f + 1.15f * at
            val alpha = if (at < 0.25f) at * 4 else (1 - at) / 0.75f
            for ((x, y) in SPARKS) drawCircle(color, 2.dp.toPx() * wide, center + Offset((x - 17).dp.toPx(), (y - 17).dp.toPx()) * wide, alpha)
        },
    )
}

@Composable
internal fun MonthCard() = Card(t("This month"), t("Compared with what you have usually spent by this day."), place = 1) {
    val session = App.session
    val books = App.books
    val month = remember(books) { books.monthSoFar }
    Lead(t("This month"), month.spent, listOf(month.line), {
        session.view.range = monthRange(Now.month)
        session.view.focus = null
        session.view.go(Page.Insights)
    })
    if (month.whole > 0) {
        Bar(month.spent / month.whole.toDouble(), Modifier.padding(top = GlimMetrics.space5), mark = month.byNow / month.whole.toDouble())
        Aside(t("A whole month usually costs you about {sum}.", "sum" to euros(month.whole)), Modifier.padding(top = 10.dp))
    }
}

@Composable
internal fun SpendingCard() = Card(t("Spending in {month}", "month" to monthName(Now.month)), place = 5) {
    val session = App.session
    val books = App.books
    val month = monthRange(Now.month)
    val parts = remember(books) { books.spentParts(month).take(4) }
    if (parts.isEmpty()) Empty(GlimPictures.empty, t("Nothing this month yet."))
    Rows {
        for ((name, sum) in parts) {
            val tint = books.category(name)?.let { tintOf(it.hue) }
            ListRow(
                name?.let(::named) ?: t("No category"),
                value = euros(sum),
                tile = { CategoryTile(name) },
                below = { Bar(sum / parts.first().sum.toDouble(), Modifier.padding(top = 7.dp), tint) },
            ) { session.toCategory(name, month) }
        }
    }
}

@Composable
internal fun DeadlineCard() = Card(t("Cancellation deadlines"), place = 2) {
    val session = App.session
    val books = App.books
    Rows {
        for ((c, by) in books.deadlines.take(3)) {
            val left = daysBetween(Now.today, by)
            val id = c.id ?: continue
            ListRow(
                c.name,
                sub = t("by {day}", "day" to farDay(by)),
                value = if (left <= 60) plural(left, "1 day", "{n} days") else null,
                tile = { CategoryTile(c.category, books.lastDebit(c.name)?.sub) },
                ask = left <= 14,
            ) { session.open(if (c.theirs) Sheet.ContractCard(id) else Sheet.Cancel(id)) }
        }
    }
}

@Composable
internal fun GoalsCard() = Card(t("Savings goals"), place = 3) {
    val session = App.session
    val goals = App.books.data.goals
    if (goals.isEmpty()) {
        Empty(GlimPictures.emptyStorage, t("What are you saving for right now?")) { Btn(t("Create a savings goal"), GlimGlyphs.add) { session.open(Sheet.GoalEdit()) } }
        return@Card
    }
    Lead(t("Savings goals"), goals.sumOf { it.saved }, listOf(t("of {sum} set aside", "sum" to euros(goals.sumOf { it.ownTarget }))), { session.view.go(Page.Goals) })
    Row(Modifier.padding(top = GlimMetrics.space5), Arrangement.spacedBy(6.dp)) {
        for (goal in goals.take(3)) GoalTile(goal, Modifier.weight(1f))
        repeat(3 - goals.size) { Spacer(Modifier.weight(1f)) }
    }
}

@Composable
private fun GoalTile(goal: Goal, modifier: Modifier) {
    val session = App.session
    val inside = euros(goal.inside)
    val of = t("of {sum}", "sum" to euros(goal.target))
    Column(
        modifier.tap(name = "${goal.name}, $inside $of") { session.open(Sheet.GoalEdit(goal.id)) }.clearAndSetSemantics {}.padding(horizontal = 2.dp, vertical = 6.dp),
        Arrangement.spacedBy(2.dp),
        Alignment.CenterHorizontally,
    ) {
        PicRing(goal.inside / goal.target.toDouble(), goal.art, goal.name)
        GlimText(goal.name, Modifier.padding(top = 6.dp), GlimTextStep.Subline, maxLines = 2, overflow = TextOverflow.Ellipsis)
        Figure(inside, weight = GlimType.strong)
        Words(of, 13)
    }
}

@Composable
internal fun LoansCard() = Card(t("Loans"), t("What you still owe isn't taken off your net worth."), place = 6) {
    val session = App.session
    val books = App.books
    val loans = books.data.loans
    if (loans.isEmpty()) {
        Empty(GlimPictures.emptyProtocol, t("Are you paying something off right now?")) { Btn(t("Add a loan"), GlimGlyphs.add) { session.open(Sheet.LoanEdit()) } }
        return@Card
    }
    val debts = remember(books) { books.debts() }
    val end = debts.end
    Lead(t("Loans"), debts.left, listOf(if (end != null) t("still owed, debt-free in {month}", "month" to farMonth(end)) else t("all paid back")), { session.view.go(Page.Loans) })
    Rows(Modifier.padding(top = GlimMetrics.space4)) { for (loan in loans.take(3)) LoanRow(loan) }
}

@Composable
internal fun LatestCard() = Card(t("Latest transactions"), place = 0) {
    val session = App.session
    val bookings = App.books.data.bookings
    if (bookings.isEmpty()) {
        Empty(GlimPictures.empty, t("There are no transactions here yet."))
        return@Card
    }
    Rows { for (b in bookings.take(4)) BookingRow(b, day = relativeDay(b.day)) }
    Btn(t("All transactions"), GlimGlyphs.viewList, Modifier.padding(top = GlimMetrics.space4), wide = true) { session.showAll() }
}

@Composable
internal fun ProjectsCard() = Card(t("Collections"), place = 2) {
    val session = App.session
    val projects = App.books.data.projects
    if (projects.isEmpty()) {
        Empty(GlimPictures.emptyShares, t("Nothing collected yet.")) { Btn(t("Create"), GlimGlyphs.add) { session.open(Sheet.ProjectEdit()) } }
        return@Card
    }
    Rows { for (p in projects.sortedByDescending { it.to }.take(2)) ProjectRow(p) }
    Btn(t("View all"), GlimGlyphs.folder, Modifier.padding(top = GlimMetrics.space4), wide = true) { session.view.go(Page.Collections) }
}

@Composable
internal fun DividendsCard() = Card(t("Dividends"), place = 3) {
    val session = App.session
    val books = App.books
    Lead(t("Dividends"), books.paidOut(), listOf(t("paid out this year")), { books.bestDepot.let { if (it == null) session.view.go(Page.Accounts) else session.view.go(Page.Account, it.id) } })
    NextPayout(books.nextPayout())
}
