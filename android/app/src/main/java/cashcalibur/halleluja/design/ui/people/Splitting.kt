package cashcalibur.halleluja.design.ui.people

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Portion
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.asTyped
import cashcalibur.halleluja.design.logic.bearers
import cashcalibur.halleluja.design.logic.currencySign
import cashcalibur.halleluja.design.logic.isEven
import cashcalibur.halleluja.design.logic.isShareable
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.nameFor
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.persons
import cashcalibur.halleluja.design.logic.portionsOf
import cashcalibur.halleluja.design.logic.shareOut
import cashcalibur.halleluja.design.logic.sharedLine
import cashcalibur.halleluja.design.logic.sharesOf
import cashcalibur.halleluja.design.logic.toCents
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Drop
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.amountOnly
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimSwitch
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.accentInk
import io.github.junkerderprovinz.glimstone.fieldSink
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType
import io.github.junkerderprovinz.glimstone.isLight

/** Says in the window of a booking who bears it, where that can be shared. */
@Composable
fun PotRow(b: Booking, onClick: () -> Unit) {
    val books = App.books
    if (books.isShareable(b)) ListRow(t("For everyone"), sub = books.sharedLine(books.sharesOf(b)), tile = { ArtTile(HAND) }, onClick = onClick)
}

@Composable
fun ContractPotRow(c: Contract) {
    val session = App.session
    val id = c.id ?: return
    if (App.books.isShareable(c)) ListRow(t("For everyone"), sub = App.books.sharedLine(c.with), tile = { ArtTile(HAND) }) { session.open(Sheet.Shared(id)) }
}

/** The step in a booking's window that says who bears it. */
@Composable
fun potStep(b: Booking, onDone: () -> Unit): FrameParts {
    val session = App.session
    val left = App.books.stillPaid(b)
    val name = nameOf(b)
    return splitParts(
        before = App.books.sharesOf(b),
        sum = left,
        turn = b.id.toLong(),
        said = if (left == -b.amount) t("This is how you split the amount") else t("This much is left after the refund"),
        leave = onDone,
        save = { portions ->
            if (session.tellConfirmed(command("putCommon", "id" to b.id, "with" to portions))) {
                onDone()
                session.say(t("{name} is split between {people}.", "name" to name, "people" to persons(portions.size)))
            }
        },
        undo = {
            if (session.tell(command("deleteCommon", "id" to b.id))) {
                onDone()
                session.sayDone(t("{name} counts fully as yours again.", "name" to name))
            }
        },
    )
}

/** Says who bears the debits of a contract from the next one on. */
@Composable
fun SharedWindow(id: String) {
    val session = App.session
    val contract = lasting(App.books.data.contracts.find { it.id == id }) ?: return
    val name = contract.name
    val leave = { session.open(Sheet.ContractCard(id)) }
    val parts = splitParts(
        before = contract.with,
        sum = contract.amount,
        turn = id.toLong(),
        said = t("This is how you split every debit"),
        note = t("This applies from the next debit on. To change a single month, open its transaction."),
        leave = leave,
        save = { portions ->
            if (session.tellConfirmed(command("putCommonContract", "name" to name, "with" to portions))) {
                leave()
                session.say(t("{name} will be split between {people} from the next debit on.", "name" to name, "people" to persons(portions.size)))
            }
        },
        undo = {
            if (session.tell(command("deleteCommonContract", "name" to name))) {
                leave()
                session.sayDone(t("From the next debit on, you pay {name} on your own again.", "name" to name))
            }
        },
    )
    SheetFrame(parts, steady = false)
}

/** Asks who bears how much of a [sum], whose odd cents start at [turn]. */
@Composable
private fun splitParts(
    before: List<Portion>?,
    sum: Long,
    turn: Long,
    said: String,
    leave: () -> Unit,
    save: suspend (List<Map<String, Any>>) -> Unit,
    undo: suspend () -> Unit,
    note: String? = null,
): FrameParts {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    val everybody = books.bearers.map { it.id }
    var on by rememberSaveable { mutableStateOf(before?.map { it.person } ?: everybody) }
    val uneven = before?.takeUnless { isEven(it.map(Portion::amount)) }.orEmpty()
    var typed by rememberSaveable { mutableStateOf(uneven.map { it.person to asTyped(it.amount) }) }
    val among = everybody.filter { it in on }
    val split = shareOut(sum, among, typed.map { (id, text) -> id to (toCents(text) ?: 0) }, turn)
    val portions = portionsOf(split.parts)
    val alone = portions.all { it["person"] == books.data.person.id }
    fun othersThan(id: String) = typed.filter { it.first != id }
    return FrameParts(
        t("For everyone"),
        at = "pot",
        back = leave,
        foot = {
            if (before != null) Drop(t("Stop sharing"), enabled = !busy.on, glyph = GlimGlyphs.undo) { session.run { busy.run(undo) } }
            Btn(t("Cancel"), GlimGlyphs.close, onClick = leave)
            Btn(if (before == null) t("Split|with people") else t("Save"), if (before == null) GlimGlyphs.check else GlimGlyphs.save, main = true, enabled = !busy.on && !alone && split.left == 0L, busy = busy.on) {
                session.run { busy.run { save(portions) } }
            }
        },
    ) {
        Sum(sum, said)
        Rows {
            for (id in everybody) {
                val name = books.nameFor(id)
                val isOn = id in on
                ListRow(name, tile = { Who(id) }, end = {
                    if (isOn) {
                        // The latest amount keeps what was typed, the others show what they come to.
                        val text = typed.lastOrNull()?.takeIf { it.first == id }?.second ?: asTyped(split.parts.getValue(id))
                        ShareField(name, text, { typed = othersThan(id) + (id to it) }) { if (typed.any { it.first == id && it.second.isBlank() }) typed = othersThan(id) }
                    }
                    ShareSwitch(name, isOn) {
                        typed = othersThan(id)
                        on = if (isOn) on - id else on + id
                    }
                })
            }
        }
        val color = GlimTheme.colors.stoneTextSub
        val centred = Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite }
        when {
            split.left < 0 -> Note(t("That's {sum} too much.", "sum" to money(-split.left)), Modifier.semantics { liveRegion = LiveRegionMode.Assertive }, GlimNoticeTone.Warn)
            alone -> GlimText(t("Switch on someone else, then you can split it."), centred, color = color, textAlign = TextAlign.Center)
            split.left > 0 -> GlimText(t("{sum} is still missing.", "sum" to money(split.left)), centred, color = color, textAlign = TextAlign.Center)
            else -> GlimText(t("That adds up exactly."), centred, color = color, textAlign = TextAlign.Center)
        }
        if (note != null) GlimText(note, step = GlimTextStep.Subline, color = GlimTheme.colors.stoneTextMuted)
    }
}

/** The sum a window is about, large over a [line] about it. */
@Composable
internal fun Sum(cents: Long, line: String) = Sum(money(cents), line)

@Composable
internal fun Sum(figure: String, line: String) = Column(Modifier.fillMaxWidth().padding(bottom = GlimMetrics.space3), Arrangement.spacedBy(GlimMetrics.space1), Alignment.CenterHorizontally) {
    Figure(figure, size = 36.sp, weight = GlimType.strong, tracking = -0.03f)
    GlimText(line, color = GlimTheme.colors.stoneTextSub, textAlign = TextAlign.Center)
}

/** What one person bears. One that is left empty goes back to an even part with [onLeave]. */
@Composable
private fun ShareField(name: String, value: String, onChange: (String) -> Unit, onLeave: () -> Unit) {
    val c = GlimTheme.colors
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    var entered by remember { mutableStateOf(false) }
    val sign = currencySign()
    val label = t("{name}, share in {sign}", "name" to name, "sign" to sign)
    BasicTextField(
        value,
        { onChange(amountOnly(it)) },
        Modifier
            .width(128.dp)
            .onFocusChanged {
                if (entered && !it.isFocused) onLeave()
                entered = it.isFocused
            }
            .semantics { contentDescription = label },
        textStyle = glimType(16.sp, GlimType.TRACKING_BODY, color = c.stoneText).copy(textAlign = TextAlign.End, fontFeatureSettings = "tnum"),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal, imeAction = ImeAction.Done),
        singleLine = true,
        interactionSource = source,
        cursorBrush = SolidColor(c.accentInk),
    ) { inner ->
        Row(
            Modifier
                .glimSurface(if (!focused) c.fieldRest else if (c.isLight) c.accentSoft else c.fieldFocus, glimOutline(c.shape.control), c.fieldSink)
                .heightIn(min = 44.dp)
                .padding(horizontal = GlimMetrics.space7),
            Arrangement.spacedBy(GlimMetrics.space3),
            Alignment.CenterVertically,
        ) {
            Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) { inner() }
            GlimText(sign, color = c.stoneTextMuted)
        }
    }
}

@Composable
private fun ShareSwitch(name: String, on: Boolean, onTurn: () -> Unit) {
    val label = t("Include {name}", "name" to name)
    Box(
        Modifier
            .size(44.dp)
            .toggleable(on, remember { MutableInteractionSource() }, indication = null, role = Role.Switch) { onTurn() }
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) { GlimSwitch(label, on, { onTurn() }, Modifier.clearAndSetSemantics {}, hideLabel = true) }
}
