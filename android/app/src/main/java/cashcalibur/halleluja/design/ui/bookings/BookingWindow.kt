package cashcalibur.halleluja.design.ui.bookings

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Goal
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.data.Pot
import cashcalibur.halleluja.design.data.Project
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Place
import cashcalibur.halleluja.design.logic.Standing
import cashcalibur.halleluja.design.logic.count
import cashcalibur.halleluja.design.logic.dropAsk
import cashcalibur.halleluja.design.logic.dropSaid
import cashcalibur.halleluja.design.logic.fedBy
import cashcalibur.halleluja.design.logic.guaranteeSaid
import cashcalibur.halleluja.design.logic.label
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.place
import cashcalibur.halleluja.design.logic.standingOf
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Busy
import cashcalibur.halleluja.design.ui.CategoryPick
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Drop
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Picked
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.Shut
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.SymbolButton
import cashcalibur.halleluja.design.ui.artParts
import cashcalibur.halleluja.design.ui.contracts.goalStep
import cashcalibur.halleluja.design.ui.insights.projectStep
import cashcalibur.halleluja.design.ui.people.PotRow
import cashcalibur.halleluja.design.ui.people.lasting
import cashcalibur.halleluja.design.ui.people.potStep
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.put

private enum class Step { Home, Choose, Picked, Art, Project, Receipt, Goal, Split, Link, Edit, Pot }

@Composable
fun BookingWindow(id: String) {
    val view = App.session.view
    // Joining the parts of a booking opens the whole and takes this one away, which must not close the new window.
    val b = lasting(App.books.booking(id), wait = view.sheet != Sheet.BookingCard(id)) ?: return
    SheetFrame(bookingParts(b))
}

@Composable
private fun bookingParts(b: Booking): FrameParts {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    var step by rememberSaveable { mutableStateOf(Step.Home) }
    var picked: Place? by rememberSaveable(stateSaver = formSaver<Place?>()) { mutableStateOf(null) }
    val home = { step = Step.Home }
    val sorted = b.category != null || !b.refundOf.isNullOrEmpty()
    fun put(place: Place, always: Boolean) = session.run { busy.run { if (session.sortBooking(b.id, place, always)) home() } }
    fun pick(place: Place) {
        when {
            busy.on -> return
            place == b.place -> home()
            b.route != null -> put(place, false)
            books.alike(b).size == 1 -> put(place, b.name.isNotEmpty())
            else -> {
                picked = place
                step = Step.Picked
            }
        }
    }
    val standing = books.standingOf(b)
    return when (step) {
        Step.Project -> projectStep(b, home)
        Step.Receipt -> receiptParts(b, home)
        Step.Split -> divideParts(b, home)
        Step.Link -> linkParts(b, home)
        Step.Edit -> editParts(b, home)
        Step.Pot -> potStep(b, home)
        Step.Art -> artStep(b, home)
        Step.Choose -> chooseStep(b, loose = false, busy, home, ::put, ::pick) { step = it }
        Step.Picked -> pickedStep(b, picked!!, busy, { step = if (b.category != null) Step.Choose else Step.Home }, ::put)
        Step.Goal, Step.Home -> when {
            step == Step.Goal && standing != null -> goalStep(standing, home)
            b.fix -> fixStep(b)
            sorted -> mainStep(b, standing) { step = it }
            else -> chooseStep(b, loose = true, busy, home, ::put, ::pick) { step = it }
        }
    }
}

/** The buttons under a booking that can be deleted. Only one entered by hand can also be edited. */
@Composable
private fun OwnFoot(b: Booking, onEdit: (() -> Unit)?) {
    val session = App.session
    val busy = rememberBusy()
    Drop(ask = dropAsk(b), enabled = !busy.on) {
        val said = dropSaid(b)
        session.run { busy.run { if (session.tell(command("deleteBooking", "id" to b.id))) session.sayDone(said) } }
    }
    Shut()
    if (onEdit != null) Btn(t("Edit"), GlimGlyphs.pencil, onClick = onEdit)
}

@Composable
private fun chooseStep(b: Booking, loose: Boolean, busy: Busy, home: () -> Unit, put: (Place, Boolean) -> Unit, pick: (Place) -> Unit, go: (Step) -> Unit): FrameParts {
    val session = App.session
    val books = App.books
    val foot: @Composable () -> Unit = { if (loose) OwnFoot(b) { go(Step.Edit) } else BackBtn(home) }
    return FrameParts(nameOf(b), at = if (loose) "open" else "choose", back = home.takeUnless { loose }, foot = foot.takeIf { !loose || b.own }) {
        if (loose) Amount(b)
        books.ideaOf(b)?.let { idea ->
            ListRow(
                t("Does this belong to {place}?", "place" to named(idea.sub ?: idea.category)),
                sub = if (idea.sub != null) t("Suggested by your AI, {category}", "category" to named(idea.category)) else t("Suggested by your AI"),
                tile = { CategoryTile(idea.category, idea.sub) },
                end = { Btn(t("Yes"), GlimGlyphs.check, enabled = !busy.on) { put(Place(idea.category, idea.sub), true) } },
            )
        }
        if (loose) CrossingRow(b)
        CategoryPick(b.place, income = true, onNew = { session.open(Sheet.CategoryEdit(assign = b.id)) }, onPick = pick)
        if (loose) Ties(b, { go(Step.Split) }) { go(Step.Link) }
    }
}

@Composable
private fun pickedStep(b: Booking, place: Place, busy: Busy, back: () -> Unit, put: (Place, Boolean) -> Unit) = FrameParts(
    nameOf(b),
    at = "picked",
    back = back,
    foot = {
        Btn(t("Only this one"), GlimGlyphs.check, enabled = !busy.on) { put(place, false) }
        Btn(t("All"), GlimGlyphs.confirm, main = true, enabled = !busy.on) { put(place, true) }
    },
) {
    Said(t("Should all transactions with {name} go into {place}?", "name" to b.name, "place" to place.label))
    PlaceRow(place, place.category?.takeIf { place.sub != null }?.let(::named), count(App.books.alike(b).size))
}

@Composable
private fun artOf(b: Booking): String {
    val books = App.books
    val category = books.category(b.category)
    return App.phone.catalog.pictureOf(b, books) ?: category?.subs?.find { it.name == b.sub }?.art ?: category?.art ?: "z-fragezeichen"
}

@Composable
private fun artStep(b: Booking, home: () -> Unit): FrameParts {
    val session = App.session
    fun paint(art: Any) = session.run { if (session.patchBooking(b.id, "art" to art)) home() }
    return artParts(
        artOf(b),
        home,
        hint = t("For example Peru or cinema"),
        foot = {
            BackBtn(home)
            if (b.art != null) Btn(t("Reset"), GlimGlyphs.undo) { paint(JsonNull) }
        },
    ) { paint(it) }
}

/** A correction of the balance, which has no category. */
@Composable
private fun fixStep(b: Booking): FrameParts {
    val session = App.session
    return FrameParts(nameOf(b), at = "fix", foot = { OwnFoot(b, onEdit = null) }) {
        Amount(b)
        Note(t("This brings the balance back in line with what was really there."))
        if (b.amount < 0) SwitchRow(t("Counts as spending"), false, tile = { ArtTile("b-kasse") }) { session.run { session.patchBooking(b.id, "aside" to false, "fix" to false) } }
        NoteField(b)
    }
}

@Composable
private fun mainStep(b: Booking, standing: Standing?, go: (Step) -> Unit): FrameParts {
    val session = App.session
    val books = App.books
    val kind = books.kindOf(b.category)
    val back = !b.refundOf.isNullOrEmpty()
    val foot: @Composable () -> Unit = { OwnFoot(b) { go(Step.Edit) } }
    return FrameParts(nameOf(b), at = "main", foot = foot.takeIf { b.own }) {
        if (b.route == null) SymbolButton(artOf(b)) { go(Step.Art) }
        Amount(b)
        if (b.amount > 0 && b.category != null && kind == null) Note(t("Money back. The amount comes off {category}.", "category" to named(b.category)))
        Rows {
            if (back) {
                PlaceRow(b.place, t("Same as the purchase"), onClick = books.booking(b.refundOf)?.let { bought -> { session.open(Sheet.BookingCard(bought.id)) } })
            } else {
                PlaceRow(b.place, if (b.sub != null) named(b.category.orEmpty()) else t("Category")) { go(Step.Choose) }
            }
            books.contract(b.contract)?.id?.let { contract -> ListRow(t("Go to the contract"), tile = { ArtTile("y-vertrag") }) { session.open(Sheet.ContractCard(contract)) } }
            CrossingRow(b)
            if (kind == null && !back) SwitchRow(t("Counts as spending"), !b.aside, tile = { ArtTile("b-kasse") }) { session.run { session.patchBooking(b.id, "aside" to !it) } }
            if (kind != Kind.Move && b.route == null && !back) {
                SwitchRow(t("For your tax return"), books.countsForTax(b), tile = { ArtTile("b-paragraf") }) { session.run { session.patchBooking(b.id, "tax" to if (it == books.taxedByCategory(b)) JsonNull else it) } }
            }
        }
        Ties(b, { go(Step.Split) }) { go(Step.Link) }
        if (b.amount < 0 && b.route == null) {
            val project = books.data.projects.find { it.id == b.project }
            Rows {
                PotRow(b) { go(Step.Pot) }
                ListRow(project?.name ?: t("Collection"), sub = if (project != null) t("Collection") else t("Such as a trip, a party or a renovation"), tile = { ArtTile(project?.art ?: "h-muenzalbum") }) { go(Step.Project) }
                ListRow(t("Receipt"), sub = b.guarantee?.let(::guaranteeSaid) ?: if (b.receipt) t("Photo attached") else t("Attach a photo"), tile = { ArtTile("beleg") }) { go(Step.Receipt) }
            }
        }
        if (standing != null) {
            val fed = books.fedBy(standing.key).joinToString(t(" and ")) { it.name }
            ListRow(t("Savings goal"), sub = if (fed.isEmpty()) t("Count towards a goal every month") else t("Counts towards {goals}", "goals" to fed), tile = { ArtTile("z-zielscheibe") }) { go(Step.Goal) }
        }
        NoteField(b)
        val alike = remember(b, books) { books.alike(b) }
        if (alike.size > 1) {
            val since = monthName(alike.minOf { it.day }.take(7))
            Small(if (b.route != null) t("{n} transfers since {month}", "n" to alike.size, "month" to since) else t("{n} transactions with {name} since {month}", "n" to alike.size, "name" to b.name, "month" to since))
        }
    }
}
