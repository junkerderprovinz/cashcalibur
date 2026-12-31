package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.logic.Share
import cashcalibur.halleluja.design.logic.Sort
import cashcalibur.halleluja.design.logic.currencySign
import cashcalibur.halleluja.design.logic.toCents
import cashcalibur.halleluja.design.logic.turned
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.BankTile
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.ForwardFoot
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Option
import cashcalibur.halleluja.design.ui.Seers
import cashcalibur.halleluja.design.ui.Select
import cashcalibur.halleluja.design.ui.ShareRow
import cashcalibur.halleluja.design.ui.SymbolButton
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.artParts
import cashcalibur.halleluja.design.ui.euroInput
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.seeing
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs

/** The question what an account is, in runs so that nobody has to read all of it. */
@Composable
internal fun SortPick(value: Sort, onChange: (Sort) -> Unit) =
    Select(t("Type of account"), Sort.runs.flatMap { (run, sorts) -> sorts.map { Option(it, it.label, group = run) } }, value, onChange = onChange)

/** The picture of an account, or the tile of the brand it is named after, and the way to another one. */
@Composable
internal fun AccountSymbol(a: Account, onClick: () -> Unit) {
    val looks = App.phone.looks
    SymbolButton(looks.artOf(a), picture = if (looks.isPictured(a)) null else ({ BankTile(looks.lookOf(a), Modifier.padding(8.dp), size = 96.dp) }), onClick = onClick)
}

private enum class HandStep { Form, Art, Share }

@Composable
internal fun ByHand(way: Way, frame: Frame) {
    val session = App.session
    val looks = App.phone.looks
    var name by rememberSaveable { mutableStateOf("") }
    var balance by rememberSaveable { mutableStateOf("") }
    var art: String? by rememberSaveable { mutableStateOf(null) }
    var said: Sort? by rememberSaveable { mutableStateOf(null) }
    var shared by rememberSaveable { mutableStateOf(emptyList<String>()) }
    var step by rememberSaveable { mutableStateOf(HandStep.Form) }
    val busy = rememberBusy()
    val called = name.trim()
    val sort = said ?: Sort.guess(name) ?: Sort.Cash
    val shown = art ?: (if (said == null) looks.guess(name) else null) ?: sort.art
    val amount = toCents(balance)
    val toForm = { step = HandStep.Form }
    val create: () -> Unit = {
        val new = command("addAccount", "name" to called, "balance" to amount, "sort" to sort.id, "art" to shown, "shared" to shared)
        session.run { if (busy.run { session.tellConfirmed(new) }) way.done(called) }
    }
    when (step) {
        HandStep.Art -> frame(
            artParts(shown, toForm, looks.pictures, t("For example piggy bank")) {
                art = it
                toForm()
            },
        )
        HandStep.Share -> frame(FrameParts(t("Share|an account"), seeing(), back = toForm, foot = { BackBtn(toForm) }) { Seers(shared) { shared = shared.turned(it) } })
        HandStep.Form -> frame(
            FrameParts(
                t("Account by hand"),
                back = way.back,
                foot = { ForwardFoot(way.back, t("Create"), GlimGlyphs.check, called.isNotEmpty() && amount != null, busy.on, create) },
            ) {
                AccountSymbol(Account(id = "", name = called, sort = sort.id, art = shown)) { step = HandStep.Art }
                Field(t("Name"), name, { name = it }, hint = t("Name, such as Cash or Savings"), typed = Typed.Name)
                SortPick(sort) { said = it }
                Field(t("What's in it now"), balance, { balance = it }, hint = t("What's in it now, in {currency}", "currency" to currencySign()), typed = Typed.Amount, clean = ::euroInput)
                ShareRow(shared) { step = HandStep.Share }
            },
        )
    }
}
