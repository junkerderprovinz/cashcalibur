package cashcalibur.halleluja.design.ui.contracts

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import cashcalibur.halleluja.design.data.Loan
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.logic.Catalog
import cashcalibur.halleluja.design.logic.LOAN_ART
import cashcalibur.halleluja.design.logic.LoanCheck
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.check
import cashcalibur.halleluja.design.logic.currencySign
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.farMonth
import cashcalibur.halleluja.design.logic.loanNow
import cashcalibur.halleluja.design.logic.missingLoanCategory
import cashcalibur.halleluja.design.logic.onlyChanges
import cashcalibur.halleluja.design.logic.plainAmount
import cashcalibur.halleluja.design.logic.putLoan
import cashcalibur.halleluja.design.logic.rateAsTyped
import cashcalibur.halleluja.design.logic.toCents
import cashcalibur.halleluja.design.logic.toRate
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Drop
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.MonthPick
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.SaveFoot
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.Shut
import cashcalibur.halleluja.design.ui.SymbolButton
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.amountOnly
import cashcalibur.halleluja.design.ui.artParts
import cashcalibur.halleluja.design.ui.people.lasting
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.encodeToJsonElement

/** A loan as it is typed. There is no picture in it until one is picked, so that the name can suggest one. */
@Serializable
private data class LoanForm(val name: String = "", val art: String? = null, val sum: String = "", val rate: String = "", val pay: String = "", val from: String = Now.month) {
    fun shownArt(catalog: Catalog): String = art ?: catalog.guess(name) ?: LOAN_ART

    /** What the fields come to. A rate that nobody can read is below zero. */
    fun loan(catalog: Catalog) = Loan("", name.trim(), shownArt(catalog), toCents(sum) ?: 0, toRate(rate) ?: -1.0, toCents(pay) ?: 0, from)
}

private fun formOf(l: Loan) = LoanForm(l.name, l.art, plainAmount(l.sum), rateAsTyped(l.rate), plainAmount(l.pay), l.from)

private enum class LoanStep { View, Form, Art, Month, Extra, Debit }

@Composable
fun LoanWindow(id: String?) {
    val session = App.session
    val books = App.books
    val catalog = App.phone.catalog
    val busy = rememberBusy()
    val old = if (id == null) null else lasting(books.data.loans.find { it.id == id }) ?: return
    var step by rememberSaveable { mutableStateOf(if (id == null) LoanStep.Form else LoanStep.View) }
    var form by rememberSaveable(stateSaver = formSaver()) { mutableStateOf(LoanForm()) }
    var opened by rememberSaveable(stateSaver = formSaver()) { mutableStateOf(LoanForm()) }
    // The name of a new loan of which nobody knows whether it arrived. The next press then changes the one that did.
    var sent by rememberSaveable { mutableStateOf<String?>(null) }
    val own = id ?: books.data.loans.find { it.name == sent }?.id.orEmpty()
    val typed = remember(books, form, opened, own) {
        form.loan(catalog).let { if (old == null) it.copy(id = own) else onlyChanges(opened.loan(catalog), it, old) }
    }
    val check = remember(books, typed) { books.check(typed) }
    val isTaken = !busy.on && books.data.loans.any { it.id != own && it.name.equals(typed.name, ignoreCase = true) }
    val toView = { step = LoanStep.View }
    val toForm = { step = LoanStep.Form }
    fun save() = session.run {
        busy.run {
            if (!session.addLoanCategory(catalog)) return@run
            val done = session.attempt {
                try {
                    session.act(session.books.putLoan(typed))
                } catch (e: Refused) {
                    if (e.code == Refused.OFFLINE) sent = typed.name
                    throw e
                }
            }
            if (done == null) return@run
            if (id == null) session.close() else toView()
            session.say(t(if (id == null) "{name} is added, to your contracts as well." else "{name} is saved.", "name" to typed.name))
        }
    }
    fun delete(l: Loan) = session.run {
        busy.run {
            if (session.tell(command("deleteLoan", "id" to l.id))) {
                session.close()
                session.sayDone(t("{name} is deleted. The transactions stay.", "name" to l.name))
            }
        }
    }
    SheetFrame(
        when {
            step == LoanStep.Art -> artParts(form.shownArt(catalog), toForm, hint = t("For example car or house")) {
                form = form.copy(art = it)
                toForm()
            }
            step == LoanStep.Month -> FrameParts(t("When was the first payment?"), at = "month", back = toForm, foot = { BackBtn(toForm) }) {
                MonthPick(form.from, last = "${Now.year.toInt() + 1}-12") {
                    form = form.copy(from = it)
                    toForm()
                }
            }
            old == null || step == LoanStep.Form -> FrameParts(
                if (old == null) t("Add a loan") else t("Edit loan"),
                at = "form",
                back = toView.takeIf { old != null },
                foot = {
                    if (old != null) Drop(ask = t("Really delete?"), enabled = !busy.on) { delete(old) }
                    SaveFoot(
                        if (old == null) t("Add|an entry") else t("Save"),
                        if (old == null) GlimGlyphs.check else GlimGlyphs.save,
                        typed.name.isNotEmpty() && check.now != null && !isTaken && !busy.on,
                        busy.on,
                        ::save,
                    )
                },
            ) { LoanFields(form, form.shownArt(catalog), isTaken, check, { form = it }) { step = it } }
            step == LoanStep.Extra -> extraParts(old, toView)
            // The debit can be found meanwhile, on another device for one.
            step == LoanStep.Debit && old.debits != null -> debitParts(old, toView)
            else -> FrameParts(
                old.name,
                at = "view",
                foot = {
                    Shut()
                    if (!old.theirs) {
                        Btn(t("Edit"), GlimGlyphs.pencil) {
                            form = formOf(old)
                            opened = form
                            toForm()
                        }
                        if (books.loanNow(old).left > 0) Btn(t("One-off payment"), Glyphs.coins, main = true) { step = LoanStep.Extra }
                    }
                },
            ) { LoanView(old) { step = LoanStep.Debit } }
        },
    )
}

private suspend fun Session.addLoanCategory(catalog: Catalog): Boolean {
    val missing = books.missingLoanCategory(catalog) ?: return true
    return tell(command("addCategories", "categories" to listOf(WIRE.encodeToJsonElement(missing))))
}

@Composable
private fun LoanFields(form: LoanForm, art: String, isTaken: Boolean, check: LoanCheck, onChange: (LoanForm) -> Unit, onStep: (LoanStep) -> Unit) {
    val sign = "sign" to currencySign()

    @Composable
    fun Warning(text: String) = Note(text, Modifier.announced(urgent = true), GlimNoticeTone.Warn)
    SymbolButton(art) { onStep(LoanStep.Art) }
    Field(t("Name"), form.name, { onChange(form.copy(name = it)) }, hint = t("Name, such as Car loan"))
    if (isTaken) Warning(t("That name is already taken."))
    Field(t("{sign} borrowed", sign), form.sum, { onChange(form.copy(sum = it)) }, hint = t("Amount borrowed, in {sign}", sign), typed = Typed.Amount, clean = ::amountOnly)
    Field(t("% interest a year"), form.rate, { onChange(form.copy(rate = it)) }, hint = t("Interest a year, in %"), typed = Typed.Amount, clean = ::amountOnly)
    Field(t("{sum} a month", "sum" to currencySign()), form.pay, { onChange(form.copy(pay = it)) }, hint = t("Monthly payment, in {sign}", sign), typed = Typed.Amount, clean = ::amountOnly)
    ListRow(t("First payment"), sub = farMonth(form.from), tile = { ArtTile("z-kalender") }) { onStep(LoanStep.Month) }
    if (check.endless) Warning(t("This payment doesn't even cover the interest. The loan would never be paid off."))
    if (check.long) Warning(t("With this payment you'd be paying for more than 100 years."))
    check.now?.let { now ->
        val said = if (now.left > 0) t("You still owe {sum} today, and the last payment is due in {month}.", "sum" to euros(now.left), "month" to farMonth(now.end.orEmpty())) else t("This loan is already paid off.")
        Note(said, Modifier.announced(), GlimNoticeTone.Ok)
    }
}
