package cashcalibur.halleluja.design.ui.people

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Expense
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Settlement
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.Transfer
import cashcalibur.halleluja.design.logic.PotMonth
import cashcalibur.halleluja.design.logic.farMonth
import cashcalibur.halleluja.design.logic.giveLine
import cashcalibur.halleluja.design.logic.givenLine
import cashcalibur.halleluja.design.logic.isAbout
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.nameFor
import cashcalibur.halleluja.design.logic.openMessage
import cashcalibur.halleluja.design.logic.orderedTransfers
import cashcalibur.halleluja.design.logic.owed
import cashcalibur.halleluja.design.logic.potLine
import cashcalibur.halleluja.design.logic.potMonths
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.transfer
import cashcalibur.halleluja.design.logic.transfers
import cashcalibur.halleluja.design.logic.withWhom
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.Face
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.Hero
import cashcalibur.halleluja.design.ui.Limited
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.Portrait
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.words.parts
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimType
import kotlin.math.abs

internal const val HAND = "z-hand"
private const val MONTHS = 3

/** The face of somebody in the pot. */
@Composable
internal fun Who(id: String) = Face(App.books.data.people.find { it.id == id }, App.books.nameFor(id))

/** What people owe each other, for the overview. */
@Composable
fun PotCard() = Card(t("Shared pot"), place = 4) {
    val session = App.session
    val books = App.books
    val sub = if (books.owed != 0L) books.withWhom else if (books.data.pot?.expenses.isNullOrEmpty()) t("You haven't shared anything yet") else null
    ListRow(books.potLine, sub = sub, tile = { ArtTile(HAND) }) { session.view.go(Page.Pot) }
}

@Composable
fun PotPage() {
    val session = App.session
    val books = App.books
    val pot = books.data.pot
    LaunchedEffect(pot == null) { if (pot == null) session.view.go(Page.Overview) }
    var count by rememberSaveable { mutableIntStateOf(MONTHS) }
    val months = remember(books) { books.potMonths }
    val settled = pot?.settlements.orEmpty()
    Paged {
        if (months.isEmpty() && settled.isEmpty() && books.transfers.isEmpty()) {
            Blank(HAND, t("What do you share?"), t("Open a transaction you paid for and tap “For everyone”. This page then shows who owes whom how much.")) {
                Btn(t("Go to transactions"), GlimGlyphs.viewList, main = true) { session.view.go(Page.Bookings) }
            }
            return@Paged
        }
        val owed = books.owed
        if (owed == 0L) {
            Blank("n-handschlag", t("All settled up"), if (books.transfers.isEmpty()) t("Nobody owes anyone anything right now.") else t("There's nothing open for you right now."))
        } else {
            Hero(if (owed > 0) t("You're owed") else t("You owe"), money(abs(owed))) { Said(books.withWhom, align = TextAlign.Center) }
        }
        if (books.transfers.isNotEmpty()) {
            Card(t("Who owes whom"), t("Everything you have paid for each other is balanced out here. That way you need as few transfers as possible."), place = 4) {
                Rows { for (x in books.orderedTransfers) TransferRow(x) }
            }
        }
        if (months.isNotEmpty()) {
            Card(t("Shared expenses"), place = 5) {
                months.take(count).forEachIndexed { i, month -> Month(month, first = i == 0) }
                if (months.size > count) Btn(t("Show older"), GlimGlyphs.moveDown, Modifier.padding(top = GlimMetrics.space4), wide = true) { count += MONTHS }
            }
        }
        if (settled.isNotEmpty()) Card(t("Settled"), place = 3) { Limited(settled, t("Show all")) { SettledRow(it) } }
    }
}

/** A page that has nothing to show yet, with the way to begin. */
@Composable
internal fun Blank(art: String, title: String, text: String, button: @Composable () -> Unit = {}) = Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
    Column(
        Modifier.widthIn(max = 320.dp).padding(horizontal = GlimMetrics.space6, vertical = GlimMetrics.space10),
        Arrangement.spacedBy(GlimMetrics.space7),
        Alignment.CenterHorizontally,
    ) {
        Portrait(art)
        BasicText(title, Modifier.semantics { heading() }, glimType(20.sp, GlimType.TRACKING_TITLE, GlimType.strong, GlimTheme.colors.stoneText).copy(lineHeight = 26.sp, textAlign = TextAlign.Center))
        Said(text, align = TextAlign.Center)
        button()
    }
}

@Composable
private fun Month(month: PotMonth, first: Boolean) {
    val c = GlimTheme.colors
    Row(
        Modifier.semantics(mergeDescendants = true) { heading() }.fillMaxWidth().padding(top = if (first) 0.dp else 26.dp, bottom = GlimMetrics.space1),
        Arrangement.SpaceBetween,
        Alignment.CenterVertically,
    ) {
        BasicText(farMonth(month.month), style = glimType(17.sp, GlimType.TRACKING_TITLE, GlimType.strong, c.stoneText).copy(lineHeight = 24.sp))
        Figure(money(month.sum), color = c.stoneTextSub)
    }
    Rows { for (e in month.expenses) ExpenseRow(e) }
}

@Composable
private fun TransferRow(x: Transfer) {
    val session = App.session
    val me = App.books.data.person.id
    ListRow(
        App.books.giveLine(x),
        sub = money(x.amount),
        tile = { Who(if (x.from == me) x.to else x.from) },
        end = if (x isAbout me) ({ Btn(t("Settled"), GlimGlyphs.check) { session.open(Sheet.Settle(x.from, x.to)) } }) else null,
    )
}

@Composable
private fun ExpenseRow(e: Expense) {
    val session = App.session
    ListRow(
        e.name,
        sub = "${App.books.nameFor(e.payer)}, ${shortDay(e.day)}",
        value = money(e.amount),
        under = if (e.mine > 0) t("your share {sum}", "sum" to money(e.mine)) else t("not included"),
        tile = { ArtTile(e.art ?: "z-fragezeichen") },
        // The amounts stay in line with those of the rows that end in a chevron.
        end = if (e.booking == null) ({ Spacer(Modifier.width(14.dp)) }) else null,
        onClick = e.booking?.let { { session.open(Sheet.BookingCard(it)) } },
    )
}

@Composable
private fun SettledRow(s: Settlement) {
    val session = App.session
    ListRow(
        App.books.givenLine(s.transfer),
        sub = shortDay(s.day),
        value = money(s.amount),
        tile = { Who(if (s.from == App.books.data.person.id) s.to else s.from) },
    ) { session.open(Sheet.Settled(s.id)) }
}

/** What is still open with somebody who is about to be removed. */
@Composable
internal fun OpenSums(id: String) {
    val books = App.books
    val open = books.transfers.filter { it isAbout id }
    if (open.isEmpty()) return
    Note(t("Something is still open in the shared pot. It is lost if you remove {name}.", "name" to books.nameFor(id)), tone = GlimNoticeTone.Warn) {
        Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space2)) { for (x in open) OpenSum(x) }
    }
}

@Composable
private fun OpenSum(x: Transfer) {
    val books = App.books
    val names = mapOf("from" to books.nameFor(x.from), "to" to books.nameFor(x.to))
    val said = buildAnnotatedString {
        parts(books.openMessage(x)).forEachIndexed { i, part ->
            if (i % 2 == 0) append(part) else if (part in names) append(names[part]) else withStyle(SpanStyle(fontWeight = GlimType.strong, fontFeatureSettings = "tnum")) { append(money(x.amount)) }
        }
    }
    BasicText(said, style = glimType(GlimMetrics.textBody, GlimType.TRACKING_BODY, color = GlimTheme.colors.stoneText).copy(lineHeight = 20.sp))
}
