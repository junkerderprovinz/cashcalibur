package cashcalibur.halleluja.design.ui.bookings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Crossing
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.SplitOf
import cashcalibur.halleluja.design.logic.NO_CATEGORY
import cashcalibur.halleluja.design.logic.Place
import cashcalibur.halleluja.design.logic.between
import cashcalibur.halleluja.design.logic.crossingOf
import cashcalibur.halleluja.design.logic.foreign
import cashcalibur.halleluja.design.logic.longDay
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.question
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.signed
import cashcalibur.halleluja.design.logic.transferTo
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.people.Sum
import cashcalibur.halleluja.design.ui.rememberAutosave
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

/** Keeps what is typed into a window while Android draws the app anew. */
internal inline fun <reified T> formSaver(): Saver<T, String> = Saver({ Json.encodeToString(it) }, { Json.decodeFromString<T>(it) })

/** Read out as soon as it appears, an [urgent] one at once. */
internal fun Modifier.announced(urgent: Boolean = false): Modifier = semantics { liveRegion = if (urgent) LiveRegionMode.Assertive else LiveRegionMode.Polite }

/** A line beside the point, such as where something comes from. */
@Composable
internal fun Small(text: String, modifier: Modifier = Modifier, align: TextAlign = TextAlign.Unspecified) =
    GlimText(text, modifier.fillMaxWidth(), GlimTextStep.Subline, color = GlimTheme.colors.stoneTextMuted, textAlign = align)

/** What a booking comes to, with its day and its account. */
@Composable
internal fun Amount(b: Booking) {
    val where = "${longDay(b.day)}, ${App.books.routeOf(b) ?: accountName(b.account)}"
    Sum(signed(b.amount), if (b.raw != null && b.currency != null) t("{where}, originally {amount}", "where" to where, "amount" to foreign(b.raw, b.currency)) else where)
}

/** The category of a booking, or what stands for one that has none. */
@Composable
internal fun PlaceRow(place: Place, sub: String?, value: String? = null, over: Boolean = false, onClick: (() -> Unit)? = null) {
    val name = named(place.sub ?: place.category ?: NO_CATEGORY)
    val sum: @Composable () -> Unit = { Figure(value.orEmpty(), color = GlimTheme.colors.statusFailText) }
    ListRow(name, sub = sub, value = value.takeUnless { over }, tile = { CategoryTile(place.category, place.sub) }, end = sum.takeIf { over }, onClick = onClick)
}

/** What the person writes wins over what the assistant took from the bank's text. */
@Composable
internal fun NoteField(b: Booking) {
    val session = App.session
    val note = App.books.noteOf(b)
    val field = rememberAutosave(b.id) { session.patchBooking(b.id, "note" to it) }
    val typed = field.text(note.text)
    val ki = note.ki && typed == note.text
    Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space3)) {
        Field(t("Note"), typed, field::type, glyph = if (ki) Glyphs.ki else GlimGlyphs.note, hint = t("Note, such as headphones"), onDone = field::flush, onLeave = field::flush)
        if (!b.purpose.isNullOrEmpty()) Small(t(if (ki) "Taken from the reference by your AI: {reference}" else "Reference: {reference}", "reference" to b.purpose))
    }
}

/** Asks whether payments onto an account that somebody else holds are spending or transfers. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun CrossingAsk(c: Crossing) {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    fun say(moves: Boolean) = session.run { busy.run { session.settle(c, moves) } }
    ListRow(
        books.between(c),
        sub = books.question(c),
        tile = { ArtTile("tausch") },
        below = {
            FlowRow(Modifier.padding(top = GlimMetrics.space4), Arrangement.spacedBy(GlimMetrics.space4), Arrangement.spacedBy(GlimMetrics.space4)) {
                Btn(t("Expense"), Glyphs.receipt, enabled = !busy.on) { say(false) }
                Btn(t("Transfer"), GlimGlyphs.sync, enabled = !busy.on) { say(true) }
            }
        },
    )
}

/** The same question in the window of a booking, where the answer can be changed later. */
@Composable
internal fun CrossingRow(b: Booking) {
    val session = App.session
    val c = App.books.crossingOf(b) ?: return
    if (c.moves == null) CrossingAsk(c) else SwitchRow(App.books.transferTo(c), c.moves, tile = { ArtTile("tausch") }) { session.run { session.settle(c, it) } }
}

/** What a booking has to do with others: its parts, and money that came back. */
@Composable
internal fun Ties(b: Booking, onSplit: () -> Unit, onLink: () -> Unit) {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    val back = books.backFor(b.id)
    val spent = b.amount < 0 && b.route == null
    val refund = books.canBeRefund(b)
    if (back.isNotEmpty()) {
        val left = books.stillPaid(b)
        Note(if (left > 0) t("That leaves {amount} you paid yourself.", "amount" to money(left)) else t("You got everything back."), tone = GlimNoticeTone.Ok)
    }
    if (back.isEmpty() && !refund && !spent) return
    val swap: @Composable () -> Unit = { ArtTile("tausch") }
    val puzzle: @Composable () -> Unit = { ArtTile("h-puzzle") }
    fun unlink() = session.run { busy.run { if (session.tell(command("unlinkRefund", "id" to b.id))) session.sayDone(t("The refund is a transaction of its own again.")) } }
    fun join(whole: SplitOf) = session.run {
        if (busy.on) return@run
        busy.run {
            if (!session.tell(command("join", "id" to whole.id))) return@run
            session.open(Sheet.BookingCard(whole.id))
            session.sayDone(t("{name} is back at {amount}.", "name" to nameOf(b), "amount" to money(-whole.sum)))
        }
    }
    Rows {
        val bought = books.booking(b.refundOf)
        if (bought != null) {
            ListRow(t("For {name}", "name" to nameOf(bought)), sub = "${shortDay(bought.day)}, ${money(-bought.amount)}", tile = swap, end = { Btn(t("Unlink"), GlimGlyphs.unlink, enabled = !busy.on) { unlink() } })
        }
        books.refundIdea(b)?.let { idea ->
            ListRow(
                t("For the purchase on {day}?", "day" to shortDay(idea.day)),
                sub = "${idea.name}, ${money(-idea.amount)}",
                tile = swap,
                end = { Btn(t("Yes"), GlimGlyphs.check, enabled = !busy.on) { session.run { busy.run { session.linkRefund(b, idea) } } } },
            )
        }
        if (refund && bought == null) ListRow(t("Count as a refund"), sub = t("Choose a transaction"), tile = swap, onClick = onLink)
        for (r in back) ListRow(t("Got {amount} back", "amount" to money(r.amount)), sub = "${r.name}, ${shortDay(r.day)}", tile = swap) { session.open(Sheet.BookingCard(r.id)) }
        if (!spent) return@Rows
        if (b.contract == null && remember(b, books) { books.refundsFor(b).isNotEmpty() }) ListRow(t("Got money back?"), sub = t("Choose a transaction"), tile = swap, onClick = onLink)
        if (b.split == null) {
            ListRow(t("Split"), sub = t("Across several categories"), tile = puzzle, onClick = onSplit)
        } else {
            ListRow(t("Join the parts again"), sub = t("Part of {amount}", "amount" to money(-b.split.sum)), tile = puzzle) { join(b.split) }
        }
    }
}
