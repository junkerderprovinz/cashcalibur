package cashcalibur.halleluja.design.ui.bookings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.logic.Piece
import cashcalibur.halleluja.design.logic.Place
import cashcalibur.halleluja.design.logic.about
import cashcalibur.halleluja.design.logic.canDivide
import cashcalibur.halleluja.design.logic.currencySign
import cashcalibur.halleluja.design.logic.label
import cashcalibur.halleluja.design.logic.leftOver
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.place
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.toCents
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.BookingTile
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.CategoryPick
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.IconBtn
import cashcalibur.halleluja.design.ui.Limited
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Nothing
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SearchField
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.amountOnly
import cashcalibur.halleluja.design.ui.people.Sum
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import kotlin.math.abs
import kotlinx.serialization.Serializable

@Serializable
private data class Portion(val key: Int, val place: Place, val text: String = "")

/** Divides one booking between several things, such as a shop that sells both food and clothes. */
@Composable
internal fun divideParts(b: Booking, onDone: () -> Unit): FrameParts {
    val session = App.session
    val busy = rememberBusy()
    var portions by rememberSaveable(stateSaver = formSaver<List<Portion>>()) { mutableStateOf(emptyList<Portion>()) }
    var picking by rememberSaveable { mutableStateOf(true) }

    /** The one that gets another category, or null for a new one. */
    var target: Int? by rememberSaveable { mutableStateOf(null) }
    if (picking) {
        val back = { if (portions.isEmpty()) onDone() else picking = false }
        return FrameParts(nameOf(b), at = "split-pick", back = back, foot = { BackBtn(back) }) {
            Said(t("What else is in the {amount}?", "amount" to money(-b.amount)))
            CategoryPick(null) { place ->
                portions = if (target == null) portions + Portion((portions.maxOfOrNull { it.key } ?: 0) + 1, place) else portions.map { if (it.key == target) it.copy(place = place) else it }
                picking = false
            }
        }
    }
    val typed = portions.map { it.text }
    val left = leftOver(b, typed)
    fun change(key: Int?) {
        target = key
        picking = true
    }
    return FrameParts(
        nameOf(b),
        at = "split",
        back = onDone,
        foot = {
            Btn(t("Cancel"), GlimGlyphs.close, onClick = onDone)
            Btn(t("Split"), GlimGlyphs.check, main = true, enabled = !busy.on && canDivide(b, typed), busy = busy.on) {
                session.run { busy.run { if (session.divide(b, portions.map { Piece(it.place.category, it.place.sub, toCents(it.text) ?: 0) })) onDone() } }
            }
        },
    ) {
        Sum(-b.amount, t("How the amount is split"))
        PlaceRow(b.place, t("The rest"), money(left), over = left <= 0)
        for (portion in portions) {
            key(portion.key) {
                PortionRow(portion, focus = portion == portions.last(), { text -> portions = portions.map { if (it.key == portion.key) it.copy(text = text) else it } }, { change(portion.key) }) { portions = portions - portion }
            }
        }
        if (left <= 0) Note(t("The parts already come to {amount}. A little has to be left over.", "amount" to money(-b.amount - left)), Modifier.announced(urgent = true), GlimNoticeTone.Warn)
        Btn(t("Another part"), GlimGlyphs.add, wide = true) { change(null) }
    }
}

@Composable
private fun PortionRow(portion: Portion, focus: Boolean, onType: (String) -> Unit, onPick: () -> Unit, onDrop: () -> Unit) = Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space4), verticalAlignment = Alignment.CenterVertically) {
    val name = portion.place.label
    Box(Modifier.size(48.dp).tap(name = t("Change {name}", "name" to name), onClick = onPick), contentAlignment = Alignment.Center) { CategoryTile(portion.place.category, portion.place.sub) }
    Field(name, portion.text, onType, Modifier.weight(1f), hint = t("{name}, in {currency}", "name" to name, "currency" to currencySign()), typed = Typed.Amount, focus = focus, clean = ::amountOnly, onDone = {})
    IconBtn(t("Remove {name}", "name" to name), GlimGlyphs.trash, size = 18.dp, boxed = true, onClick = onDrop)
}

private const val FIRST = 6

/** Ties money that came back to what was bought, from either end. */
@Composable
internal fun linkParts(b: Booking, onDone: () -> Unit): FrameParts {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    var find by rememberSaveable { mutableStateOf("") }
    val back = b.amount > 0
    val fitting = remember(books, b) { if (back) books.purchasesFor(b) else books.refundsFor(b) }
    val list = remember(fitting, find) { fitting.about(find) }
    fun link(other: Booking) = session.run {
        if (!busy.on) busy.run { if (if (back) session.linkRefund(b, other) else session.linkRefund(other, b)) onDone() }
    }
    return FrameParts(t("Choose a transaction"), at = "link", back = onDone, foot = { BackBtn(onDone) }) {
        Said(
            if (back) t("What is the {amount} for? It's fine if only part of it came back.", "amount" to money(b.amount))
            else t("Which money belongs to {name}? It's fine if only part of it came back.", "name" to nameOf(b)),
        )
        SearchField(if (back) t("Search for a purchase") else t("Search for money that came in"), find, hint = if (back) t("Name or amount of the purchase") else t("Name or amount")) { find = it }
        key(find.trim()) {
            Limited(list, t("Show all"), FIRST) { x ->
                val left = books.stillPaid(x)
                ListRow(nameOf(x), sub = shortDay(x.day), value = money(abs(x.amount)), under = if (back && left != -x.amount) t("{amount} left", "amount" to money(left)) else null, tile = { BookingTile(x) }) { link(x) }
            }
        }
        if (list.isEmpty()) Nothing(if (find.isNotBlank()) t("Nothing found for “{text}”.", "text" to find.trim()) else if (back) t("No purchase fits this.") else t("No money that could fit has come in since then."))
    }
}
