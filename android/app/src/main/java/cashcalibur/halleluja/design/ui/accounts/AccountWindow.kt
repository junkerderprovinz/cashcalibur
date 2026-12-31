package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.logic.Books
import cashcalibur.halleluja.design.logic.Share
import cashcalibur.halleluja.design.logic.candidates
import cashcalibur.halleluja.design.logic.currencySign
import cashcalibur.halleluja.design.logic.cutBy
import cashcalibur.halleluja.design.logic.given
import cashcalibur.halleluja.design.logic.moved
import cashcalibur.halleluja.design.logic.onlyHere
import cashcalibur.halleluja.design.logic.plainAmount
import cashcalibur.halleluja.design.logic.said
import cashcalibur.halleluja.design.logic.sharedWith
import cashcalibur.halleluja.design.logic.toCents
import cashcalibur.halleluja.design.logic.turnFor
import cashcalibur.halleluja.design.logic.whatGoes
import cashcalibur.halleluja.design.logic.whatStays
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.AccountTile
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Busy
import cashcalibur.halleluja.design.ui.Drop
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.ForwardFoot
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SaveFoot
import cashcalibur.halleluja.design.ui.Seers
import cashcalibur.halleluja.design.ui.ShareRow
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.Tile
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.artParts
import cashcalibur.halleluja.design.ui.euroInput
import cashcalibur.halleluja.design.ui.people.turnFor
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.seeing
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTheme
import kotlinx.serialization.json.JsonObject

private enum class AccountStep { Form, Art, Share, Join, Delete }

/** What somebody has changed about the account [a] and not saved yet. */
@Stable
private class Draft(books: Books, val a: Account) {
    val byHand = a.bank == null
    val sayable = books.isSayable(a)

    /** Only an account that somebody keeps themselves has a balance to begin with. */
    val begins = !a.connected && sayable
    private val first = a.balance - moved(books.data.bookings.filter { it.account == a.id })
    var name by mutableStateOf(named(a.name))
    var art by mutableStateOf(a.art)
    var sort by mutableStateOf(a.said)
    var start by mutableStateOf(plainAmount(first))

    /** What to store, which for a name that came with the app is not what the field shows. */
    private val called get() = if (name.trim() == named(a.name)) a.name else name.trim()
    val shown get() = a.copy(name = called, art = art, sort = sort.id)
    val ready get() = name.isNotBlank() && (!begins || toCents(start) != null)

    val patch: JsonObject
        get() = command(
            "patchAccount",
            "id" to a.id,
            "name" to called,
            // The server goes by the name where nobody has said what an account is, so a new name could change what is chosen here.
            "sort" to sort.id.takeIf { sayable && (sort != a.said || called != a.name) },
            "art" to art?.takeIf { byHand },
            "opening" to toCents(start)?.takeIf { begins && it != first },
        )
}

@Composable
fun AccountWindow(id: String) {
    val books = App.books
    val a = lasting(books.account(id)?.takeIf(books::isMine)) ?: return
    val draft = remember { Draft(books, a) }
    var step by rememberSaveable { mutableStateOf(AccountStep.Form) }
    val busy = rememberBusy()
    val toForm = { step = AccountStep.Form }
    when (step) {
        AccountStep.Form -> AccountForm(a, draft, busy) { step = it }
        AccountStep.Art -> SheetFrame(
            artParts(App.phone.looks.artOf(draft.shown), toForm, App.phone.looks.pictures, t("For example piggy bank")) {
                draft.art = it
                toForm()
            },
        )
        AccountStep.Share -> ShareStep(a, toForm)
        AccountStep.Join -> JoinStep(a, busy, toForm)
        AccountStep.Delete -> DeleteStep(a, busy, toForm)
    }
}

@Composable
private fun AccountForm(a: Account, draft: Draft, busy: Busy, go: (AccountStep) -> Unit) {
    val session = App.session
    val books = App.books
    val save: () -> Unit = {
        session.run {
            if (busy.run { session.tell(draft.patch) }) {
                session.close()
                session.say(t("{name} is saved.", "name" to draft.name.trim()))
            }
        }
    }
    SheetFrame(
        t("Edit account"),
        hint = if (a.archived) null else whatArchivingDoes(books, a),
        steady = true,
        foot = {
            Drop { go(AccountStep.Delete) }
            SaveFoot(enabled = draft.ready, busy = busy.on, onSave = save)
        },
    ) {
        if (a.bank == null) {
            AccountSymbol(draft.shown) { go(AccountStep.Art) }
        } else {
            Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space6), verticalAlignment = Alignment.CenterVertically) {
                AccountTile(a)
                GlimText(named(a.bank), color = GlimTheme.colors.stoneTextSub)
            }
        }
        Field(t("Name"), draft.name, { draft.name = it }, typed = Typed.Name)
        if (draft.sayable) SortPick(draft.sort) { draft.sort = it }
        if (draft.begins) Field(t("Opening balance"), draft.start, { draft.start = it }, hint = t("Opening balance in {currency}", "currency" to currencySign()), typed = Typed.Amount, clean = ::euroInput)
        ShareRow(a.given, books.sharedWith(a)) { go(AccountStep.Share) }
        if (a.connected && !a.archived && books.candidates(a).isNotEmpty()) ListRow(t("Merge with an account of your own"), tile = { Tile(GlimGlyphs.link) }) { go(AccountStep.Join) }
        if (a.archived) {
            Btn(t("Bring back"), GlimGlyphs.restore, wide = true, enabled = !busy.on) {
                session.run {
                    busy.run { session.bringBack(a) }
                    session.close()
                }
            }
        } else {
            Btn(t("Archive|an account"), GlimGlyphs.archive, wide = true, enabled = !busy.on) { session.run { busy.run { session.archive(a) } } }
        }
    }
}

private fun whatArchivingDoes(books: Books, a: Account): String = listOf(
    if (books.worthOf(a) != 0L) t("Archiving hides the account, and it no longer counts towards your net worth.") else t("Archiving hides the account."),
    books.cutBy(a)?.let { t("{bank} is disconnected, the transactions stay.", "bank" to named(it)) } ?: t("The transactions stay."),
).joinToString(" ")

@Composable
private fun ShareStep(a: Account, back: () -> Unit) {
    val session = App.session
    SheetFrame(t("Share|an account"), seeing(), back, { BackBtn(back) }, steady = true) {
        Seers(a.given, listOf(a)) { person -> session.run { session.turnFor(listOf(a.id), person) } }
    }
}

@Composable
private fun JoinStep(a: Account, busy: Busy, back: () -> Unit) {
    val session = App.session
    val own = App.books.candidates(a)
    var same: String? by rememberSaveable { mutableStateOf(null) }
    val picked = own.find { it.id == same }
    SheetFrame(
        t("Which account is this?"),
        back = back,
        steady = true,
        foot = { ForwardFoot(back, t("Merge"), GlimGlyphs.check, picked != null, busy.on) { if (picked != null) session.run { busy.run { session.join(a, picked) } } } },
    ) { OwnPick(a, own, picked, apart = false) { same = it } }
}

@Composable
private fun DeleteStep(a: Account, busy: Busy, back: () -> Unit) {
    val session = App.session
    val books = App.books
    var along by rememberSaveable { mutableStateOf(false) }
    SheetFrame(
        t("Delete {name}?", "name" to named(a.name)),
        back = back,
        steady = true,
        foot = {
            Btn(t("Cancel"), GlimGlyphs.close) { session.close() }
            Btn(t("Delete"), GlimGlyphs.trash, ask = t("Really delete?"), enabled = !busy.on) { session.run { busy.run { session.delete(a, along) } } }
        },
    ) {
        Said(books.whatGoes(a, along))
        if (books.onlyHere(a).free > 0) SwitchRow(t("Delete these contracts too"), along, tile = { ArtTile("y-vertrag") }) { along = it }
        val kept = if (a.archived) null else books.whatStays(a)
        if (kept != null) ListRow(t("Archive it instead"), sub = kept, tile = { ArtTile("z-kiste") }) { if (!busy.on) session.run { busy.run { session.archive(a) } } }
    }
}
