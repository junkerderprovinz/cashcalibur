package cashcalibur.halleluja.design.ui.people

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.arrived
import cashcalibur.halleluja.design.logic.asTyped
import cashcalibur.halleluja.design.logic.givenLine
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.toCents
import cashcalibur.halleluja.design.logic.transfer
import cashcalibur.halleluja.design.logic.transfers
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.AmountInput
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.BookingTile
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Cap
import cashcalibur.halleluja.design.ui.Choice
import cashcalibur.halleluja.design.ui.Drop
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Options
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.SaveFoot
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.Shut
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTheme

/** How many bookings are offered as the money of a transfer. */
private const val OFFERED = 3

@Composable
private fun placeOf(b: Booking) = "${shortDay(b.day)}, ${named(App.books.account(b.account)?.name.orEmpty())}"

@Composable
fun SettleWindow(from: String, to: String) {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    val transfer = lasting(books.transfers.find { it.from == from && it.to == to }) ?: return
    val offers = remember { books.arrived(transfer).take(OFFERED) }
    var picked by rememberSaveable { mutableStateOf(offers.find { it.amount == transfer.amount }?.id) }
    var text by rememberSaveable { mutableStateOf(asTyped(transfer.amount)) }
    val amount = toCents(text) ?: 0
    val most = transfer.amount
    SheetFrame(
        books.givenLine(transfer),
        hint = if (offers.isEmpty() && from == books.data.person.id) t("Your transfer counts as an expense as usual.") else null,
        foot = {
            SaveFoot(t("Settled"), GlimGlyphs.check, !busy.on && amount in 1..most, busy.on) {
                session.run {
                    busy.run {
                        if (session.tell(command("settle", "from" to from, "to" to to, "amount" to amount, "booking" to picked))) {
                            session.close()
                            session.say(t("{sum} is settled.", "sum" to money(amount)))
                        }
                    }
                }
            }
        },
    ) {
        AmountInput(t("Amount"), text) { text = it }
        if (amount > most) {
            Note(t("Only {sum} is open.", "sum" to money(most)), Modifier.semantics { liveRegion = LiveRegionMode.Assertive }, GlimNoticeTone.Warn)
        } else {
            val said = if (amount < most) t("{sum} is open", "sum" to money(most)) else t("That makes you even")
            GlimText(said, Modifier.fillMaxWidth(), color = GlimTheme.colors.stoneTextSub, textAlign = TextAlign.Center)
        }
        if (offers.isNotEmpty()) {
            Cap(t("Did the money come in with one of these transactions?"), t("The transaction then doesn't count as income."))
            val none = Choice<String?>(null, t("None of these|transactions"), t("If it was cash, for example"))
            Options(t("Transaction"), offers.map { Choice<String?>(it.id, it.name, placeOf(it), money(it.amount)) } + none, picked) { id ->
                picked = id
                text = asTyped(offers.find { it.id == id }?.amount ?: most)
            }
        }
    }
}

@Composable
fun SettledWindow(id: String) {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    val settlement = lasting(books.data.pot?.settlements?.find { it.id == id }) ?: return
    val tied = books.booking(settlement.booking)
    val offers = if (settlement.booking != null) emptyList() else books.arrived(settlement.transfer).filter { it.amount == settlement.amount }.take(OFFERED)
    SheetFrame(
        books.givenLine(settlement.transfer),
        foot = {
            Drop(t("Take back"), t("Really take back?"), !busy.on, GlimGlyphs.undo) {
                session.run {
                    busy.run {
                        if (session.tell(command("unsettle", "id" to id))) {
                            session.close()
                            session.sayDone(t("The amount is open again."))
                        }
                    }
                }
            }
            Shut()
        },
    ) {
        Sum(settlement.amount, shortDay(settlement.day))
        if (tied != null) ListRow(tied.name, sub = t("Doesn't count as income"), tile = { BookingTile(tied) }) { session.open(Sheet.BookingCard(tied.id)) }
        if (offers.isNotEmpty()) {
            Cap(t("Did the money come in with this transaction?"), t("It then doesn't count as income."))
            Rows {
                for (b in offers) {
                    ListRow(b.name, sub = placeOf(b), tile = { BookingTile(b) }, end = {
                        Btn(t("Yes"), GlimGlyphs.check, enabled = !busy.on) {
                            session.run { busy.run { if (session.tell(command("settledWith", "id" to id, "booking" to b.id))) session.say(t("{name} no longer counts as income.", "name" to b.name)) } }
                        }
                    })
                }
            }
        }
    }
}
