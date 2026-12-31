package cashcalibur.halleluja.design.ui.bookings

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Place
import cashcalibur.halleluja.design.logic.bringing
import cashcalibur.halleluja.design.logic.bookable
import cashcalibur.halleluja.design.logic.categoryWord
import cashcalibur.halleluja.design.logic.dayWord
import cashcalibur.halleluja.design.logic.editing
import cashcalibur.halleluja.design.logic.heldBy
import cashcalibur.halleluja.design.logic.joined
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.place
import cashcalibur.halleluja.design.logic.plainAmount
import cashcalibur.halleluja.design.logic.toCents
import cashcalibur.halleluja.design.ui.AccountTile
import cashcalibur.halleluja.design.ui.AmountInput
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.CategoryPick
import cashcalibur.halleluja.design.ui.DateWheels
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.Tile
import cashcalibur.halleluja.design.ui.WriteRow
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.accentInk
import kotlin.math.abs

/** A row that leads to a choice and asks for it while there is none. */
@Composable
internal fun PickRow(name: String, glyph: GlimGlyphData, value: String?, under: String? = null, onClick: () -> Unit) {
    val missing: @Composable () -> Unit = {
        val c = GlimTheme.colors
        GlimText(t("Choose"), weight = GlimType.medium, color = c.accentInk)
        GlimGlyph(GlimGlyphs.forward, size = 14.dp, color = c.stoneTextMuted)
    }
    ListRow(name, value = value, under = under, tile = { Tile(glyph) }, end = missing.takeIf { value == null }, onClick = onClick)
}

@Composable
internal fun accountName(id: String?): String = named(App.books.account(id)?.name.orEmpty())

@Composable
internal fun categoryStep(value: Place?, home: () -> Unit, income: Boolean = false, only: String? = null, onPick: (Place) -> Unit) = FrameParts(t("Which category?"), at = "category", back = home, foot = { BackBtn(home) }) {
    CategoryPick(value, income = income, only = only) {
        onPick(it)
        home()
    }
}

/** Only accounts without a connection can be chosen, the others get their bookings from the bank. */
@Composable
internal fun accountStep(value: String?, home: () -> Unit, onPick: (String) -> Unit): FrameParts {
    val session = App.session
    val books = App.books
    return FrameParts(t("Which account?"), at = "account", back = home, foot = { BackBtn(home) }) {
        if (books.bookable.isEmpty()) {
            Said(t("Transactions you add by hand go to an account of your own, such as cash. You can create one under accounts."))
            Btn(t("Go to accounts"), Glyphs.wallet, wide = true) {
                session.close()
                session.view.go(Page.Accounts)
            }
        }
        Rows {
            for (a in books.bookable) {
                ListRow(named(a.name), sub = books.heldBy(a), value = money(books.worthOf(a)), tile = { AccountTile(a) }, plain = true, picked = a.id == value) {
                    onPick(a.id)
                    home()
                }
            }
        }
        val others = books.bringing
        if (others.isNotEmpty()) Small(t(if (others.size == 1) "{banks} sends its transactions by itself." else "{banks} send their transactions by themselves.", "banks" to joined(others)))
    }
}

@Composable
internal fun dayStep(value: String, home: () -> Unit, onPick: (String) -> Unit): FrameParts {
    val last = remember { maxOf(value, Now.today) }
    val first = App.books.longAgo
    return FrameParts(
        t("On which day?"),
        at = "day",
        back = home,
        foot = {
            if (value != Now.today) Btn(t("Today"), GlimGlyphs.calendar) { onPick(Now.today) }
            Btn(t("Done"), GlimGlyphs.check, main = true, onClick = home)
        },
    ) { DateWheels(t("Day"), value, last, first = first, onPick = onPick) }
}

private enum class EditStep { Form, Category, Account, Day }

/** Changes what somebody entered by hand. */
@Composable
internal fun editParts(b: Booking, onDone: () -> Unit): FrameParts {
    val session = App.session
    val busy = rememberBusy()
    var step by rememberSaveable { mutableStateOf(EditStep.Form) }
    var amount by rememberSaveable { mutableStateOf(plainAmount(abs(b.amount))) }
    var name by rememberSaveable { mutableStateOf(b.name) }
    var place by rememberSaveable(stateSaver = formSaver<Place?>()) { mutableStateOf(b.place.takeIf { it.category != null }) }
    var day by rememberSaveable { mutableStateOf(b.day) }
    var account by rememberSaveable { mutableStateOf(b.account) }
    val home = { step = EditStep.Form }
    val cents = toCents(amount) ?: 0
    fun save() = session.run {
        busy.run {
            if (session.attempt { session.actAll(editing(b, name, cents, day, account, place)) } == null) return@run
            onDone()
            session.sayDone(t("{name} has been changed.", "name" to name.trim()))
        }
    }
    return when (step) {
        EditStep.Category -> categoryStep(place, home, income = true) { place = it }
        EditStep.Account -> accountStep(account, home) { account = it }
        EditStep.Day -> dayStep(day, home) { day = it }
        EditStep.Form -> FrameParts(
            nameOf(b),
            at = "edit",
            back = onDone,
            foot = {
                Btn(t("Cancel"), GlimGlyphs.close, onClick = onDone)
                Btn(t("Save"), GlimGlyphs.save, main = true, enabled = !busy.on && cents > 0 && name.isNotBlank(), busy = busy.on) { save() }
            },
        ) {
            if (b.split == null) {
                AmountInput(t("Amount"), amount) { amount = it }
            } else {
                Amount(b)
                Note(t("You can change the amount once the parts are joined again."))
            }
            Rows {
                WriteRow(if (b.amount < 0) t("What for") else t("Where from"), GlimGlyphs.note, t("Name"), name) { name = it }
                if (b.refundOf.isNullOrEmpty() && b.route == null) PickRow(t("Category"), Glyphs.pie, categoryWord(place, out = true)) { step = EditStep.Category }
                PickRow(t("Account"), Glyphs.wallet, accountName(account)) { step = EditStep.Account }
                PickRow(t("Day"), GlimGlyphs.calendar, dayWord(day)) { step = EditStep.Day }
            }
        }
    }
}
