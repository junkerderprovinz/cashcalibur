package cashcalibur.halleluja.design.ui.contracts

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.style.TextAlign
import cashcalibur.halleluja.design.data.Loan
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.LOAN_ART
import cashcalibur.halleluja.design.logic.Owed
import cashcalibur.halleluja.design.logic.debts
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.farMonth
import cashcalibur.halleluja.design.logic.loanNow
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Blank
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.Curve
import cashcalibur.halleluja.design.ui.Hero
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.Point
import cashcalibur.halleluja.design.ui.Portrait
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.ThingRow
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs

@Composable
fun LoansPage() = Paged {
    val session = App.session
    val books = App.books
    if (books.data.loans.isEmpty()) {
        Blank(t("Are you paying something off?"), t("Add your loan. Then you can see how much you still owe and when the last payment is due."), { Portrait(LOAN_ART) }) {
            Btn(t("Add a loan"), GlimGlyphs.add, main = true) { session.open(Sheet.LoanEdit()) }
        }
        return@Paged
    }
    val debts = remember(books) { books.debts() }
    var picked by rememberSaveable { mutableIntStateOf(0) }
    val at = minOf(picked, debts.ahead.size)
    val here = debts.ahead.getOrNull(at - 1)
    Hero(if (here != null) t("Still owed in {month}", "month" to farMonth(here.month)) else t("Still to pay off"), money(here?.left ?: debts.left)) {
        Said(if (debts.left > 0) t("{sum} a month, debt-free in {month}", "sum" to money(debts.pay), "month" to farMonth(debts.end.orEmpty())) else t("Everything is paid off"), align = TextAlign.Center)
    }
    if (debts.ahead.isNotEmpty()) Ahead(debts.left, debts.ahead, at) { picked = it }
    Card(t("Your loans"), t("You can add a one-off payment to any loan. After that the monthly payment goes down, or you're done sooner."), place = 6) {
        Rows { for (l in books.data.loans) LoanRow(l) }
    }
}

@Composable
fun LoanRow(l: Loan) {
    val session = App.session
    val books = App.books
    val now = remember(books, l) { books.loanNow(l) }
    val isOwed = now.left > 0
    ThingRow(
        l.art,
        l.name,
        euros(now.left),
        sub = if (isOwed) t("until {month}", "month" to farMonth(now.end.orEmpty())) else t("paid off"),
        under = if (isOwed) t("{sum} a month", "sum" to money(now.pay)) else null,
        share = now.share,
    ) { session.open(Sheet.LoanEdit(l.id)) }
}

@Composable
internal fun Ahead(left: Long, ahead: List<Owed>, at: Int, onPick: (Int) -> Unit) {
    val today = Point(left, t("today"), "${t("Today")}, ${euros(left)}")
    Curve(listOf(today) + ahead.map { Point(it.left, farMonth(it.month), "${farMonth(it.month)}, ${euros(it.left)}") }, at, t("Month"), now = 0, onPick = onPick)
}
