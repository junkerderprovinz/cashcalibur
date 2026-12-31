package cashcalibur.halleluja.design.ui.contracts

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Books
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Span
import cashcalibur.halleluja.design.logic.changeLine
import cashcalibur.halleluja.design.logic.costLine
import cashcalibur.halleluja.design.logic.farDay
import cashcalibur.halleluja.design.logic.farMonth
import cashcalibur.halleluja.design.logic.isMonthly
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.monthShort
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.nextDebitLine
import cashcalibur.halleluja.design.logic.noticeOf
import cashcalibur.halleluja.design.logic.over
import cashcalibur.halleluja.design.logic.paidIn
import cashcalibur.halleluja.design.logic.perMonth
import cashcalibur.halleluja.design.logic.reserveLine
import cashcalibur.halleluja.design.logic.rhythmLine
import cashcalibur.halleluja.design.logic.rhythms
import cashcalibur.halleluja.design.logic.sayNotice
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.spellPeriod
import cashcalibur.halleluja.design.logic.termEnd
import cashcalibur.halleluja.design.logic.wayOut
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Aside
import cashcalibur.halleluja.design.ui.BookingTile
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Cap
import cashcalibur.halleluja.design.ui.Drop
import cashcalibur.halleluja.design.ui.Fact
import cashcalibur.halleluja.design.ui.Facts
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.PeriodPick
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.Shut
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.drawnTo
import cashcalibur.halleluja.design.ui.people.ContractPotRow
import cashcalibur.halleluja.design.ui.people.Sum
import cashcalibur.halleluja.design.ui.people.lasting
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberMessages
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import kotlin.math.roundToLong

private const val DEBITS = 4

@Composable
fun ContractWindow(id: String) {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    val c = lasting(books.data.contracts.find { it.id == id }) ?: return
    val loan = books.data.loans.find { it.name == c.name }
    SheetFrame(
        c.name,
        foot = {
            if (!c.theirs) {
                Drop(t("Not a contract"), t("Really remove?"), !busy.on) {
                    session.run {
                        busy.run {
                            if (session.tell(command("deleteContract", "name" to c.name))) {
                                session.close()
                                session.sayDone(t("{name} is no longer among your contracts.", "name" to c.name))
                            }
                        }
                    }
                }
            }
            Shut()
            if (!c.theirs && loan == null && wayOut(c) != null) Btn(t("Cancellation"), GlimGlyphs.mail) { session.open(Sheet.Cancel(id)) }
        },
    ) {
        Sum(c.amount, costLine(c))
        changeLine(c)?.let { Note(it) }
        if (c.isMonthly) Prices(c)
        Facts(books.factsOf(c, isLoan = loan != null) { session.open(Sheet.Notice(id)) })
        Fitting(c)
        ContractPotRow(c)
        if (loan != null) ListRow(t("Go to the loan"), sub = t("What you still owe, interest and one-off payment"), tile = { ArtTile(loan.art) }) { session.open(Sheet.LoanEdit(loan.id)) }
        if (loan == null && c.until != null) {
            Note(t(if (c.over) "Cancelled. The contract ended in {month}." else "Cancelled. The contract ends in {month}.", "month" to farMonth(c.until)), Modifier.announced(), GlimNoticeTone.Ok)
        }
        if (!c.isMonthly) Debits(c)
        if (c.theirs) Aside(t("Only whoever created this contract can change it.")) else if (loan == null) Arrangements(id, c)
    }
}

private fun Books.factsOf(c: Contract, isLoan: Boolean, toTerms: () -> Unit): List<Fact> = buildList {
    val terms = toTerms.takeUnless { c.theirs }
    val end = termEnd(c)
    nextDebitLine(c)?.let { add(Fact(t("Next debit"), it)) }
    if (!c.account.isNullOrEmpty()) add(Fact(t("Account"), accountName(c.account)))
    add(Fact(if (c.start != null && c.start > Now.today) t("Starts") else t("Running since"), if (c.start != null) farDay(c.start) else farMonth(c.from)))
    if (end != null && !isLoan) add(Fact(t("Minimum term"), t("{term}, until {day}", "term" to spellPeriod("${c.term}m"), "day" to farDay(end)), terms))
    if (c.until != null) add(Fact(if (c.over) t("Ended") else t("Ends"), farMonth(c.until)))
    if (isLoan) {
        add(Fact(t("Notice period"), sayNotice(c.notice).ifEmpty { t("ends with the last payment") }))
    } else {
        add(Fact(if ((c.term ?: 0) > 0) t("Notice period") else t("Term and cancellation"), noticeOf(c).ifEmpty { t("not known yet") }, terms))
    }
}

@Composable
private fun Prices(c: Contract) {
    val months = App.books.months
    val paid = months.map(c::paidIn)
    val top = paid.max().coerceAtLeast(1)
    val said = months.indices.joinToString { "${monthName(months[it])} ${money(paid[it])}" }
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 4.dp).clearAndSetSemantics {
            role = Role.Image
            contentDescription = said
        },
        Arrangement.spacedBy(6.dp),
    ) { months.forEachIndexed { i, month -> Price(month, paid[i].toFloat() / top) } }
}

@Composable
private fun RowScope.Price(month: String, share: Float) = Column(Modifier.weight(1f), Arrangement.spacedBy(4.dp), Alignment.CenterHorizontally) {
    val c = GlimTheme.colors
    val isNow = month == Now.month
    val at = drawnTo(share)
    Canvas(Modifier.fillMaxWidth().height(56.dp)) {
        val wide = minOf(size.width, 44.dp.toPx())
        val high = maxOf(size.height * at.value, 3.dp.toPx())
        val round = 4.dp.toPx()
        // The lower corners lie below the edge, so only the upper ones are round.
        clipRect { drawRoundRect(if (isNow) c.accent else c.stoneSurface3, Offset((size.width - wide) / 2, size.height - high), Size(wide, high + round), CornerRadius(round)) }
    }
    GlimText(monthShort(month), step = GlimTextStep.Subline, weight = if (isNow) GlimType.strong else GlimType.medium, color = if (isNow) c.stoneText else c.stoneTextSub)
}

private val Booking.debited: String get() = money(-(split?.sum ?: amount))

@Composable
private fun Debits(c: Contract) {
    val debits = App.books.data.bookings.filter { it.contract == c.name }.take(DEBITS)
    if (debits.isEmpty()) return
    Cap(t("Debited so far"), modifier = Modifier.semantics { heading() })
    Facts(debits.map { Fact(shortDay(it.day), it.debited) })
}

/** Debits that may belong to a contract as well, which one tap ties to it. */
@Composable
private fun Fitting(c: Contract) {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    val list = c.fitting.mapNotNull(books::booking)
    if (list.isEmpty()) return
    Column {
        Cap(t("Does this belong here too?"), t("{tap} the transaction to make it part of this contract. Whoever can see the transaction can then see the contract too.", "tap" to t("Tap")))
        Rows {
            for (b in list) {
                ListRow(nameOf(b), sub = "${shortDay(b.day)}, ${books.accountName(b.account)}", value = b.debited, tile = { BookingTile(b) }) {
                    if (!busy.on) {
                        session.run {
                            busy.run {
                                if (session.tell(command("tieDebit", "name" to c.name, "booking" to b.id))) {
                                    session.sayDone(t("The transaction from {day} now belongs to {name}.", "day" to shortDay(b.day), "name" to c.name))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/** What the person can say about a contract: its rhythm, whether money is put aside for it, the reminder and what the letter needs. */
@Composable
private fun Arrangements(id: String, c: Contract) {
    val session = App.session
    val messages = rememberMessages()
    val change = { patch: (Contract) -> Contract ->
        session.run { session.patchContract(id, patch) }
        Unit
    }
    val often = t("How often|a contract is debited")
    Column {
        Cap(often, App.books.rhythmLine(c))
        PeriodPick(often, rhythms.map { "${it.every}m" to it.label }, "${c.every ?: 1}m", listOf(Span.Months), later = true) { period, _ ->
            change { it.copy(every = period.dropLast(1).toInt()) }
        }
    }
    Rows {
        if (!c.isMonthly) {
            SwitchRow(t("Set aside {sum} every month", "sum" to money(c.perMonth.roundToLong())), c.reserve == true, hint = reserveLine(c), tile = { ArtTile("z-sparferkel") }) { on -> change { it.copy(reserve = on) } }
        }
        SwitchRow(t("Remind me to cancel"), c.remind, tile = { ArtTile("z-glocke") }) { on ->
            if (on) messages.set(true)
            change { it.copy(remind = on, remindFrom = if (on) Now.today else it.remindFrom) }
        }
    }
    if (c.remind && c.until == null) ReminderPick(c) { at -> change { it.copy(remindIn = at, remindFrom = Now.today) } }
    if (wayOut(c) != null) PapersFields(id)
}
