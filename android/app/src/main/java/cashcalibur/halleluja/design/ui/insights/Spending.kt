package cashcalibur.halleluja.design.ui.insights

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.showBookings
import cashcalibur.halleluja.design.data.toCategory
import cashcalibur.halleluja.design.logic.NO_CATEGORY
import cashcalibur.halleluja.design.logic.Part
import cashcalibur.halleluja.design.logic.Place
import cashcalibur.halleluja.design.logic.Range
import cashcalibur.halleluja.design.logic.Usual
import cashcalibur.halleluja.design.logic.WHOLE
import cashcalibur.halleluja.design.logic.byCategory
import cashcalibur.halleluja.design.logic.coverOf
import cashcalibur.halleluja.design.logic.earned
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.filterOf
import cashcalibur.halleluja.design.logic.label
import cashcalibur.halleluja.design.logic.longDay
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.newestProjects
import cashcalibur.halleluja.design.logic.place
import cashcalibur.halleluja.design.logic.reviewFor
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.spentAll
import cashcalibur.halleluja.design.logic.spentLine
import cashcalibur.halleluja.design.logic.stillComing
import cashcalibur.halleluja.design.logic.whenOf
import cashcalibur.halleluja.design.logic.windowOf
import cashcalibur.halleluja.design.logic.yearToShow
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Bar
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Hero
import cashcalibur.halleluja.design.ui.HeroLine
import cashcalibur.halleluja.design.ui.Limited
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.overview.monthSteps
import cashcalibur.halleluja.design.ui.overview.rememberDay
import cashcalibur.halleluja.design.ui.tintOf
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import kotlin.math.roundToLong

/** What was spent, up to the day under the finger. */
@Composable
internal fun SpendTop() {
    val session = App.session
    val books = App.books
    val shown = shownDays()
    val day = rememberDay(shown)
    val until = day.upTo(shown)
    val partly = day.isPartOf(shown)
    val out = remember(books, until) { books.spentAll(until) }
    Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space5)) {
        val label = if (partly) t("Spent up to {day}", "day" to shortDay(day.day)) else t("Spent {when}", "when" to whenOf(shown))
        Hero(label, money(out), months = monthSteps(session.view.shownRange, session)) { HeroLine(if (partly) longDay(day.day) else remember(books, shown) { books.spentLine(shown) }) }
        SpendingLine(day, remember(books, shown) { books.spending(books.bookingsIn(shown)) }, t("Spending"), of = books::spentAll)
    }
}

@Composable
internal fun SpendCards() {
    val session = App.session
    val books = App.books
    val shown = shownDays()
    Card(t("Spending"), if (shown.month != null) t("The mark shows what you usually spend in a whole month.") else null, place = 0) {
        val list = remember(books, shown) { books.byCategory(shown) }
        val most = list.maxOfOrNull { maxOf(it.sum, it.often) } ?: 0
        if (list.isEmpty()) Empty(t("You spent nothing in this period."))
        Limited(list, t("All categories"), first = 6) { SpentRow(it, shown, most.toDouble()) }
    }
    Card(t("Income|all of it"), place = 3) {
        IncomeRows(shown)
        Btn(t("All income"), GlimGlyphs.viewList, Modifier.padding(top = GlimMetrics.space4), wide = true) { session.toCategory(INCOME, shown) }
    }
    val aside = remember(books, shown) { books.data.categories.filter { it.kind != null && it.kind != Kind.In }.map { Part(it.name, books.spentIn(it.name, shown)) }.filter { it.sum > 0 } }
    if (aside.isNotEmpty()) {
        Card(t("Everything else"), t("This money stays with you. You set it aside or move it between your accounts."), place = 5) {
            Rows { for (part in aside) ListRow(named(part.name!!), value = euros(part.sum), tile = { CategoryTile(part.name) }) { session.toCategory(part.name, shown) } }
        }
    }
    Card(t("Collections"), t("What something has cost altogether, across all categories."), place = 2) {
        val newest = books.newestProjects
        Rows { for (p in newest.take(4)) ProjectRow(p) }
        if (newest.isEmpty()) {
            Btn(t("Create a collection"), GlimGlyphs.add, wide = true) { session.open(Sheet.ProjectEdit()) }
        } else {
            Btn(t("See all"), GlimGlyphs.folder, Modifier.padding(top = GlimMetrics.space4), wide = true) { session.view.go(Page.Collections) }
        }
    }
    Card(t("Review"), place = 4) {
        Rows {
            books.reviewFor(shown.month)?.let { month ->
                ListRow(t("Your {month}", "month" to monthName(month)), sub = t("What stood out, and what is coming up"), tile = { ArtTile(coverOf(month)) }) { session.view.go(Page.Review, month) }
            }
            ListRow(t("Your year {year}", "year" to books.yearToShow), sub = t("A review to swipe through"), tile = { ArtTile("p-feuerwerk") }) { session.view.go(Page.Review) }
        }
    }
}

@Composable
private fun SpentRow(c: Usual, shown: Range, most: Double) {
    val session = App.session
    val more = c.sum - c.often
    ListRow(
        named(c.name ?: NO_CATEGORY),
        value = if (c.sum < 0) t("{amount} back", "amount" to euros(-c.sum)) else euros(c.sum),
        under = when {
            c.sum < 0 -> null
            shown.isLong -> t("{amount} a month", "amount" to euros((c.sum / shown.monthCount).roundToLong()))
            c.often > 0 && more >= NOTICEABLE -> t("{amount} more than usual", "amount" to euros(more))
            else -> null
        },
        tile = { CategoryTile(c.name) },
        below = if (c.sum < 0) null else ({ Bar(c.sum / most, Modifier.padding(top = 7.dp), App.books.category(c.name)?.let { tintOf(it.hue) }, mark = c.often / most) }),
    ) { session.toCategory(c.name, shown) }
}

private const val NOTICEABLE = 1000

@Composable
private fun IncomeRows(shown: Range) {
    val session = App.session
    val books = App.books
    val (dated, salary) = remember(books, shown) { books.stillComing(shown) }
    val earned = remember(books, shown) { books.earned(shown) }
    if (dated.isEmpty() && salary == null && earned.isEmpty()) Empty(t("No money came in during this period."))
    Rows {
        for (b in dated) ComingRow(b.sub?.let(::named) ?: b.name, b.day, b.amount, b.place) { session.open(Sheet.BookingCard(b.id)) }
        if (salary != null) ComingRow(salary.sub?.let(::named) ?: salary.name, salary.day, salary.amount, Place(salary.category, salary.sub)) { session.open(books.windowOf(salary)) }
        for ((place, sum) in earned) {
            ListRow(place.label, value = euros(sum), tile = { CategoryTile(place.category, place.sub) }) { session.showBookings(filterOf(shown).copy(category = place.category, sub = place.sub ?: WHOLE)) }
        }
    }
}

@Composable
private fun ComingRow(name: String, day: String, amount: Long, place: Place, onClick: () -> Unit) =
    ListRow(name, sub = t("Due on {day}", "day" to shortDay(day)), value = euros(amount), tile = { CategoryTile(place.category, place.sub) }, onClick = onClick)
