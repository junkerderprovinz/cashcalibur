package cashcalibur.halleluja.design.ui.bookings

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.logic.Entered
import cashcalibur.halleluja.design.logic.Understood
import cashcalibur.halleluja.design.logic.asOrder
import cashcalibur.halleluja.design.logic.bookable
import cashcalibur.halleluja.design.logic.categoryWord
import cashcalibur.halleluja.design.logic.dayWord
import cashcalibur.halleluja.design.logic.excuse
import cashcalibur.halleluja.design.logic.label
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.renamed
import cashcalibur.halleluja.design.logic.rhythmFor
import cashcalibur.halleluja.design.logic.rhythms
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.ui.AmountInput
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Cap
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Pick
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Seg
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.Tile
import cashcalibur.halleluja.design.ui.Typing
import cashcalibur.halleluja.design.ui.WriteRow
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberCamera
import cashcalibur.halleluja.design.ui.rememberDictation
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimUnitField
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

private enum class AddStep { Form, Category, Account, Day, Often }

/** Adds the booking and hangs its receipt on it. */
private suspend fun Session.add(e: Entered, paper: Paper?) {
    val commands = e.commands()
    val added = attempt { if (commands.size == 1) act(commands[0]) else actAll(commands).jsonArray.last() } ?: return
    // Without its photo the booking still stands, and the reason has been said.
    val whole = paper == null || attachReceipt(added.jsonPrimitive.content, paper)
    close()
    if (whole) say(t("{name} for {sum} has been added to {account}.", "name" to e.title, "account" to named(books.account(e.account)?.name.orEmpty()), "sum" to money(e.cents)))
}

@Composable
fun AddWindow(monthly: Boolean, account: String?) {
    val session = App.session
    val books = App.books
    val files = LocalContext.current.contentResolver
    var e by rememberSaveable(stateSaver = formSaver<Entered>()) { mutableStateOf(Entered(account ?: books.bookable.firstOrNull()?.id, if (monthly) 1 else 0)) }
    var dictated by rememberSaveable { mutableStateOf(false) }
    var paper: Paper? by remember { mutableStateOf(null) }
    var read by remember { mutableStateOf(false) }
    var step by rememberSaveable { mutableStateOf(AddStep.Form) }
    val home = { step = AddStep.Form }
    val saving = rememberBusy()
    val reading = rememberBusy()
    val thinking = rememberBusy()
    val shoot = rememberCamera { photo ->
        session.run {
            reading.run {
                val taken = paperOf(files, photo)
                val seen = if (session.books.confided(e.account)) session.readReceipt(taken, e.account?.let { "account=$it" }.orEmpty()) else null
                paper = taken
                read = seen != null
                if (seen != null) e = e.with(seen)
            }
        }
    }
    val dictate = rememberDictation { text ->
        session.run {
            thinking.run {
                val said = session.attempt { WIRE.decodeFromJsonElement<Understood>(session.server.ask("POST", "ki/ask", buildJsonObject { put("question", asOrder(text)) })) } ?: return@run
                val entry = said.entry ?: return@run session.say(said.excuse)
                dictated = true
                e = e.with(entry).copy(account = account ?: entry.account)
            }
        }
    }
    val ki = books.data.ki
    val parts = when (step) {
        AddStep.Category -> categoryStep(e.place, home, only = INCOME.takeUnless { e.out }, onPick = { e = e.placed(it) })
        AddStep.Account -> accountStep(e.account, home) { e = e.copy(account = it) }
        AddStep.Day -> dayStep(e.day, home) { e = e.copy(picked = it) }
        AddStep.Often -> oftenStep(e.every, once = !monthly, home) { e = e.copy(every = it) }
        AddStep.Form -> FrameParts(
            if (monthly) t("Add a contract") else t("Add a transaction"),
            at = if (dictated) "told" else "form",
            foot = {
                if (thinking.on) {
                    Typing()
                } else {
                    Btn(t("Cancel"), GlimGlyphs.close) { session.close() }
                    if (dictate != null && !monthly && e.out && ki.on && ki.entry) Btn(t("Dictate"), Glyphs.mic, onClick = dictate)
                    Btn(t("Add|a transaction"), GlimGlyphs.save, main = true, enabled = e.isReady && !reading.on && !saving.on, busy = saving.on) { session.run { saving.run { session.add(e, paper.takeIf { e.out }) } } }
                }
            },
        ) {
            if (dictated) Note(t("Taken from what you said. Have a quick look before you add it."), Modifier.announced(), GlimNoticeTone.Ok)
            AmountInput(t("Amount"), e.amount) { e = e.copy(amount = it) }
            if (!monthly) {
                Seg(t("Type"), listOf(Pick(true, t("Expense")), Pick(false, t("Income"))), e.out) { e = e.copy(out = it).placed(null) }
            }
            Rows {
                WriteRow(if (e.out) t("What for") else t("Where from"), GlimGlyphs.note, if (e.out) t("Such as a bakery") else t("Such as a flea market"), e.name) { e = books.renamed(e, it) }
                PickRow(t("Category"), Glyphs.pie, categoryWord(e.place, e.out), if (e.ruled) t("from your rules") else null) { step = AddStep.Category }
                PickRow(t("Account"), Glyphs.wallet, e.account?.let { accountName(it) }) { step = AddStep.Account }
                PickRow(t("Day"), GlimGlyphs.calendar, dayWord(e.day)) { step = AddStep.Day }
                if (e.out) PickRow(t("How often"), GlimGlyphs.sync, if (e.every > 0) rhythmFor(e.every).label else t("Once")) { step = AddStep.Often }
                if (!monthly && e.out && ki.on && ki.receipts) {
                    val state = if (reading.on) t("Reading it") else if (paper != null) t("Attached") else t("Take a photo|when adding a transaction")
                    ListRow(t("Receipt"), Modifier.announced(), value = state, under = if (read && !reading.on) t("and read") else null, tile = { Tile(Glyphs.receipt) }) { if (!reading.on) shoot() }
                }
            }
        }
    }
    SheetFrame(parts)
}

@Composable
private fun oftenStep(every: Int, once: Boolean, home: () -> Unit, onPick: (Int) -> Unit) = FrameParts(t("How often?"), at = "often", back = home, foot = { BackBtn(home) }) {
    val choices = rhythms.map { it.every to it.label }
    Rows {
        for ((months, label) in if (once) listOf(0 to t("Once")) + choices else choices) {
            ListRow(label, plain = true, picked = months == every) {
                onPick(months)
                home()
            }
        }
    }
    Cap(t("Your own interval"))
    GlimUnitField(every, onPick, t("months"), Modifier.fillMaxWidth(), t("Your own interval in months"), min = 1, max = 60)
}
