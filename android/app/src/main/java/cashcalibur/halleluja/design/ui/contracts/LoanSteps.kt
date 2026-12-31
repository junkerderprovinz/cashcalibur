package cashcalibur.halleluja.design.ui.contracts

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import cashcalibur.halleluja.design.data.Debit
import cashcalibur.halleluja.design.data.Extra
import cashcalibur.halleluja.design.data.Loan
import cashcalibur.halleluja.design.logic.LoanNow
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Owed
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.farMonth
import cashcalibur.halleluja.design.logic.interestSaved
import cashcalibur.halleluja.design.logic.loanNow
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.nextPayment
import cashcalibur.halleluja.design.logic.percent
import cashcalibur.halleluja.design.logic.putLoan
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.toCents
import cashcalibur.halleluja.design.ui.AmountInput
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Aside
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.Bar
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Choice
import cashcalibur.halleluja.design.ui.Fact
import cashcalibur.halleluja.design.ui.Facts
import cashcalibur.halleluja.design.ui.ForwardFoot
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Limited
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Nothing
import cashcalibur.halleluja.design.ui.Options
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.people.Sum
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTheme

private const val LESS = "less"
private const val SOONER = "sooner"

@Composable
internal fun LoanView(l: Loan, onDebit: () -> Unit) {
    val books = App.books
    val now = remember(books, l) { books.loanNow(l) }
    var picked by rememberSaveable { mutableIntStateOf(0) }
    val at = minOf(picked, now.ahead.size)
    val here = now.ahead.getOrNull(at - 1)
    Sum(here?.left ?: now.left, if (here != null) t("still owed in {month}", "month" to farMonth(here.month)) else t("still owed of {sum}", "sum" to euros(l.sum)))
    Bar(now.share)
    if (now.left > 0) {
        Ahead(now.left, now.ahead.map { Owed(it.month, it.left) }, at) { picked = it }
        Facts(
            buildList {
                add(Fact(t("Monthly payment"), money(now.pay)))
                add(Fact(t("Next payment"), books.nextPayment(l, now.next.orEmpty())))
                add(Fact(t("Paid off"), farMonth(now.end.orEmpty())))
                add(Fact(t("Still to come"), plural(now.months, "1 payment", "{n} payments")))
                add(Fact(t("Interest rate"), if (l.rate > 0) percent(l.rate) else t("no interest")))
                if (l.rate > 0) add(Fact(t("Interest until the end"), money(now.interest)))
            },
        )
        if (!l.theirs && l.debits != null) ListRow(t("Debit"), sub = t("None found yet"), tile = { ArtTile("z-rechnung") }, onClick = onDebit)
    } else {
        Note(t("You did it! This loan is paid off."), tone = GlimNoticeTone.Ok)
    }
    if (l.extras.isNotEmpty()) Rows { for (e in l.extras) ExtraRow(l, e) }
    if (l.theirs) Aside(t("Only whoever created its contract can change this loan."))
}

@Composable
private fun ExtraRow(l: Loan, e: Extra) {
    val session = App.session
    val busy = rememberBusy()
    ListRow(
        t("{sum} paid extra", "sum" to money(e.amount)),
        sub = "${shortDay(e.day)}, ${if (e.mode == LESS) t("lower payment") else t("done sooner")}",
        tile = { ArtTile("z-muenzstapel") },
        end = if (l.theirs) null else ({
            Btn(t("Remove"), GlimGlyphs.trash, ask = t("Really?"), enabled = !busy.on) {
                session.run { busy.run { if (session.tell(session.books.putLoan(l.copy(extras = l.extras - e)))) session.sayDone(t("The one-off payment is removed.")) } }
            }
        }),
    )
}

/** The step that asks which of the regular bookings is the payment. */
@Composable
internal fun debitParts(l: Loan, back: () -> Unit): FrameParts {
    val session = App.session
    val busy = rememberBusy()
    val debits = l.debits.orEmpty()
    fun tie(d: Debit) = session.run {
        busy.run {
            if (session.tell(session.books.putLoan(l, d))) {
                back()
                session.say(t("{debit} now belongs to {loan}.", "debit" to d.name, "loan" to l.name))
            }
        }
    }
    return FrameParts(t("Which transaction is the payment?"), at = "debit", back = back, foot = { BackBtn(back) }) {
        if (debits.isEmpty()) {
            Nothing(t("No regular transaction fits right now. The payment has to have been debited three times first."))
        } else {
            Said(t("{tap} the transaction that pays off {loan}. That way the payment only counts once.", "tap" to t("Tap"), "loan" to l.name))
            Limited(debits, t("Show all")) { d ->
                ListRow(d.name, sub = t("Every month, last on {day}", "day" to shortDay(d.day)), value = money(d.amount), tile = { CategoryTile(d.category, d.sub) }) { if (!busy.on) tie(d) }
            }
        }
    }
}

/** The step for a payment on top of the monthly ones, with what it changes either way. */
@Composable
internal fun extraParts(l: Loan, back: () -> Unit): FrameParts {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    var text by rememberSaveable { mutableStateOf("") }
    var mode by rememberSaveable { mutableStateOf(LESS) }
    val amount = toCents(text) ?: 0
    // The payment can be in the loan already while its answer got lost, so another press sends the same loan again.
    var sent by remember(amount, mode) { mutableStateOf<Loan?>(null) }
    val now = remember(books, l) { books.loanNow(l) }
    fun with(mode: String, amount: Long) = l.copy(extras = l.extras + Extra(Now.today, amount, mode))
    fun put() = session.run {
        busy.run {
            val paid = sent ?: with(mode, minOf(amount, now.left)).also { sent = it }
            val then = session.books.loanNow(paid)
            if (!session.tell(session.books.putLoan(paid))) return@run
            back()
            session.say(
                when {
                    then.left == 0L -> t("That pays off {loan}.", "loan" to l.name)
                    mode == LESS -> t("Your new monthly payment is {sum}.", "sum" to money(then.pay))
                    else -> t("You'll be done in {month}.", "month" to farMonth(then.end.orEmpty()))
                },
            )
        }
    }
    return FrameParts(
        t("One-off payment"),
        at = "extra",
        back = back,
        foot = { ForwardFoot(back, t("Add|an entry"), GlimGlyphs.check, amount > 0 && !busy.on, busy.on, ::put) },
    ) {
        AmountInput(t("One-off payment"), text, focus = true) { text = it }
        GlimText(t("You still owe {sum}", "sum" to money(now.left)), Modifier.fillMaxWidth(), color = GlimTheme.colors.stoneTextSub, textAlign = TextAlign.Center)
        if (amount > 0 && amount >= now.left) {
            Note(t("That pays off the whole loan. You don't need more than {sum}.", "sum" to money(now.left)), Modifier.announced(), GlimNoticeTone.Ok)
        } else {
            val (less, sooner) = remember(books, l, amount) { listOf(LESS, SOONER).map { books.loanNow(with(it, amount)) } }
            Options(t("What this changes"), waysOf(now, less, sooner, isTyped = amount > 0), mode) { mode = it }
        }
        Aside(t("You have to transfer the money yourself. Ask your bank first whether the extra payment costs anything."))
    }
}

@Composable
private fun waysOf(now: LoanNow, less: LoanNow, sooner: LoanNow, isTyped: Boolean): List<Choice<String>> {
    @Composable
    fun saved(then: LoanNow) = interestSaved(now, then)?.let { t("{sum} interest saved", "sum" to euros(it)) }

    @Composable
    fun instead(new: String, old: String) = t("{new} instead of {old}", "new" to new, "old" to old)
    val end = farMonth(now.end.orEmpty())
    return listOf(
        Choice(LESS, t("Less each month"), if (isTyped) instead(money(less.pay), money(now.pay)) else t("Still done in {month}", "month" to end), saved(less)),
        Choice(SOONER, t("Done sooner"), if (isTyped) instead(farMonth(sooner.end.orEmpty()), end) else t("The payment stays {sum}", "sum" to money(now.pay)), saved(sooner)),
    )
}
