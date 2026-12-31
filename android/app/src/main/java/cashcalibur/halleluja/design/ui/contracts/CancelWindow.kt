package cashcalibur.halleluja.design.ui.contracts

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Autosave
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Papers
import cashcalibur.halleluja.design.data.Sender
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.cancelLine
import cashcalibur.halleluja.design.logic.farMonth
import cashcalibur.halleluja.design.logic.isUrgent
import cashcalibur.halleluja.design.logic.lastMonth
import cashcalibur.halleluja.design.logic.letterFor
import cashcalibur.halleluja.design.logic.letterTitle
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Aside
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Cap
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.MonthPick
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.copy
import cashcalibur.halleluja.design.ui.people.lasting
import cashcalibur.halleluja.design.ui.rememberAutosave
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberSave
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.encodeToJsonElement

/** One thing the other side knows a contract by. */
private enum class Paper(val of: Papers.() -> String?, val with: Papers.(String) -> Papers) {
    Customer({ customer }, { copy(customer = it) }),
    Number({ number }, { copy(number = it) }),
    Company({ company }, { copy(company = it) }),
    Street({ street }, { copy(street = it) }),
    Town({ town }, { copy(town = it) }),
}

/** A field that keeps something with a contract while it is typed. */
private class PaperField(val saved: String, val auto: Autosave) {
    val text: String get() = auto.text(saved)
}

@Composable
private fun rememberPaper(contract: String, paper: Paper): PaperField {
    val session = App.session
    val auto = rememberAutosave(contract, paper) { text -> session.patchContract(contract) { it.copy(papers = paper.with(it.papers ?: Papers(), text)) } }
    return PaperField(App.books.data.contracts.find { it.id == contract }?.papers?.let(paper.of).orEmpty(), auto)
}

@Composable
private fun SavedField(label: String, saved: String, field: Autosave, hint: String = label, typed: Typed = Typed.Name) =
    Field(label, field.text(saved), field::type, hint = hint, typed = typed, onLeave = field::flush)

@Composable
internal fun PapersFields(contract: String) = Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space3)) {
    @Composable
    fun Line(label: String, paper: Paper, typed: Typed = Typed.Name) = rememberPaper(contract, paper).let { SavedField(label, it.saved, it.auto, typed = typed) }
    Cap(t("Contract details"), modifier = Modifier.semantics { heading() })
    Line(t("Customer number"), Paper.Customer, Typed.Code)
    Line(t("Contract number"), Paper.Number, Typed.Code)
    Line(t("Provider"), Paper.Company)
    Line(t("Street and number"), Paper.Street)
    Line(t("Postcode and town"), Paper.Town)
}

/** Writes the letter that cancels a contract, and marks it as sent. */
@Composable
fun CancelWindow(id: String) {
    val session = App.session
    val busy = rememberBusy()
    val c = lasting(App.books.data.contracts.find { it.id == id }) ?: return
    var asksEnd by rememberSaveable { mutableStateOf(false) }
    fun mark(until: String?) = session.run {
        busy.run {
            if (session.patchContract(id) { it.copy(until = until) } && until != null) {
                session.say(t(if (until < Now.month) "{name} ended in {month}." else "{name} ends in {month}.", "name" to c.name, "month" to farMonth(until)))
                session.close()
            }
        }
    }
    SheetFrame(
        if (asksEnd) {
            endParts(c, { asksEnd = false }) { if (!busy.on) mark(it) }
        } else {
            letterParts(id, c) { sent ->
                val until = if (sent) lastMonth(c) else null
                if (sent && until == null) asksEnd = true else mark(until)
            }
        },
    )
}

@Composable
private fun letterParts(id: String, c: Contract, onSent: (Boolean) -> Unit): FrameParts {
    val session = App.session
    val context = LocalContext.current
    val save = rememberSave()
    val me = session.prefs.me

    @Composable
    fun mine(field: String, with: Sender.(String) -> Sender) =
        rememberAutosave(field) { text -> session.prefer(JsonObject(mapOf("me" to WIRE.encodeToJsonElement(session.prefs.me.with(text))))) }
    val name = mine("name") { copy(name = it) }
    val street = mine("street") { copy(street = it) }
    val town = mine("town") { copy(town = it) }
    val customer = rememberPaper(id, Paper.Customer)
    val letter = letterFor(c, Sender(name.text(me.name), street.text(me.street), town.text(me.town)), customer.text)
    val isReady = name.text(me.name).isNotBlank()
    return FrameParts(
        t("Prepare your cancellation"),
        at = "letter",
        back = { session.open(Sheet.ContractCard(id)) },
        foot = {
            Btn(t("Save"), GlimGlyphs.save, enabled = isReady) { save("${letterTitle(c)}.txt", "text/plain") { it.write(letter.toByteArray()) } }
            Btn(t("Copy"), GlimGlyphs.copy, main = true, enabled = isReady) { context.copy(session, letter, t("The letter is copied.")) }
        },
    ) {
        val colors = GlimTheme.colors
        Note(cancelLine(c), tone = if (isUrgent(c)) GlimNoticeTone.Warn else GlimNoticeTone.Neutral)
        SavedField(t("Your name"), me.name, name)
        SavedField(t("Your street and number"), me.street, street)
        SavedField(t("Your postcode and town"), me.town, town)
        SavedField(t("Customer number"), customer.saved, customer.auto, t("Customer number, if you have one"), Typed.Code)
        SelectionContainer {
            BasicText(
                letter,
                Modifier.fillMaxWidth().glimSurface(colors.stoneSurface2, glimOutline(colors.shape.control)).padding(GlimMetrics.space8),
                glimType(14.sp, GlimType.TRACKING_BODY, color = colors.stoneText).copy(lineHeight = 22.sp),
            )
        }
        Aside(t("You have to send the letter yourself, by post, by email or through your customer account."))
        SwitchRow(t("It's been sent"), c.until != null, tile = { ArtTile("o-einschreiben") }, onChange = onSent)
    }
}

private const val YEARS_AHEAD = 5

/** Asks for the month a contract ends in where its notice does not tell. It cannot have ended before its last debit. */
@Composable
private fun endParts(c: Contract, back: () -> Unit, onPick: (String) -> Unit): FrameParts {
    val first = App.books.lastDebit(c.name)?.day?.take(7) ?: c.from
    val year = maxOf(first.take(4), Now.year)
    return FrameParts(t("When does the contract end?"), at = "end", back = back, foot = { BackBtn(back) }) {
        MonthPick(year, first = first, last = "${year.toInt() + YEARS_AHEAD}-12", onPick = onPick)
    }
}
