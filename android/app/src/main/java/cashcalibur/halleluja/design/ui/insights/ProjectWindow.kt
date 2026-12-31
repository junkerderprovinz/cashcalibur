package cashcalibur.halleluja.design.ui.insights

import androidx.compose.foundation.lazy.items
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
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Project
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.Spot
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.allWords
import cashcalibur.halleluja.design.logic.asTyped
import cashcalibur.halleluja.design.logic.collected
import cashcalibur.halleluja.design.logic.costOf
import cashcalibur.halleluja.design.logic.count
import cashcalibur.halleluja.design.logic.currencySign
import cashcalibur.halleluja.design.logic.gathers
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.nextDayOf
import cashcalibur.halleluja.design.logic.offeredFor
import cashcalibur.halleluja.design.logic.onlyChanges
import cashcalibur.halleluja.design.logic.sent
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.signed
import cashcalibur.halleluja.design.logic.spell
import cashcalibur.halleluja.design.logic.toCents
import cashcalibur.halleluja.design.logic.words
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Aside
import cashcalibur.halleluja.design.ui.BookingTile
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Cap
import cashcalibur.halleluja.design.ui.Drop
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Keywords
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.RangeWheels
import cashcalibur.halleluja.design.ui.SaveFoot
import cashcalibur.halleluja.design.ui.SearchField
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.SymbolButton
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.amountOnly
import cashcalibur.halleluja.design.ui.artParts
import cashcalibur.halleluja.design.ui.people.lasting
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

private enum class ProjectStep { Form, Art, Days }

/** Creates a collection, or changes the one with this [id]. */
@Composable
fun ProjectWindow(id: String?) {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    val project = books.data.projects.find { it.id == id }
    val old = remember { project }
    if (id != null) lasting(project)
    var step by rememberSaveable { mutableStateOf(ProjectStep.Form) }
    var name by rememberSaveable { mutableStateOf(old?.name.orEmpty()) }
    var art by rememberSaveable { mutableStateOf(old?.art) }
    var from by rememberSaveable { mutableStateOf(old?.from ?: Now.today) }
    var to by rememberSaveable { mutableStateOf(old?.to ?: nextDayOf(Now.today, 7)) }
    var budget by rememberSaveable { mutableStateOf(old?.budget?.let(::asTyped).orEmpty()) }
    var words by rememberSaveable { mutableStateOf(old?.words.orEmpty()) }
    var word by rememberSaveable { mutableStateOf("") }
    var early by rememberSaveable { mutableStateOf(old?.early == true) }
    val shown = art ?: App.phone.catalog.guess(name) ?: "reisen"
    val typed = Project(id.orEmpty(), name.trim(), shown, from, to, toCents(budget)?.takeIf { it != 0L }, allWords(words, word), early)
    val opened = remember { typed }
    val form = { step = ProjectStep.Form }

    fun save() = session.run {
        busy.run {
            val next = session.books.data.projects.find { it.id == id }?.let { onlyChanges(opened, typed, it) } ?: typed
            val saved = session.attempt { session.act(command("putProject", "project" to next.sent)).jsonObject } ?: return@run
            session.say(savedSaid(next.name, saved.getValue("added").jsonPrimitive.int, isNew = id == null))
            session.close()
            if (id != null) return@run
            val new = saved.getValue("id").jsonPrimitive.content
            session.view.go(Page.Collections, new)
            if (next.from <= Now.today) session.open(Sheet.Collect(new))
        }
    }

    fun drop() = session.run {
        busy.run {
            val gone = session.books.data.projects.find { it.id == id }?.name ?: return@run
            if (!session.tell(command("deleteProject", "id" to id))) return@run
            session.close()
            if (session.view.here == Spot(Page.Collections, id)) session.view.back()
            session.sayDone(t("{name} is deleted. The transactions stay.", "name" to gone))
        }
    }

    SheetFrame(
        when (step) {
            ProjectStep.Art -> artParts(shown, form, hint = t("For example Italy or moving house")) {
                art = it
                form()
            }
            ProjectStep.Days -> FrameParts(t("From when to when?"), at = "days", back = form, foot = { Btn(t("Done"), GlimGlyphs.check, main = true, onClick = form) }) {
                RangeWheels(from, to, first = books.longAgo, last = "${Now.year.toInt() + 2}-12-31") { a, b ->
                    from = a
                    to = b
                }
            }
            ProjectStep.Form -> FrameParts(
                if (id == null) t("New collection") else t("Edit collection"),
                at = "form",
                foot = {
                    if (id != null) Drop(ask = t("Really delete?"), enabled = !busy.on, onClick = ::drop)
                    val isReady = name.isNotBlank() && (budget.isBlank() || toCents(budget) != null) && !busy.on
                    SaveFoot(if (id == null) t("Create") else t("Save"), if (id == null) GlimGlyphs.check else GlimGlyphs.save, isReady, busy.on, ::save)
                },
            ) {
                SymbolButton(shown) { step = ProjectStep.Art }
                Field(t("Name"), name, { name = it }, hint = t("Name, such as Italy in May"), typed = Typed.Name)
                ListRow(t("Period"), sub = spell(from, to), tile = { ArtTile("z-kalender") }) { step = ProjectStep.Days }
                val sign = "sign" to currencySign()
                Field(t("{sign} budget", sign), budget, { budget = it }, hint = t("Budget in {sign}, if you have one", sign), typed = Typed.Amount, clean = ::amountOnly)
                Cap(t("Rule"))
                Keywords(words, word, t("Keyword, such as {word}", "word" to typed.name.ifEmpty { "Peru" }), { words = it }, { word = it }) { Aside(ruleSaid(typed)) }
                if (typed.words.isNotEmpty()) SwitchRow(t("Before the period too, such as deposits"), early, tile = { ArtTile("z-kalender") }) { early = it }
            }
        },
    )
}

private fun savedSaid(name: String, added: Int, isNew: Boolean): String {
    val value = "name" to name
    return when {
        added == 0 -> if (isNew) t("{name} is set up.", value) else t("{name} is saved.", value)
        isNew -> plural(added, "{name} is set up, and 1 transaction was added.", "{name} is set up, and {n} transactions were added.", value)
        else -> plural(added, "{name} is saved, and 1 transaction was added.", "{name} is saved, and {n} transactions were added.", value)
    }
}

/** What the words of a collection do. */
@Composable
private fun ruleSaid(p: Project): String {
    if (p.words.isEmpty()) return t("If a keyword appears in the name, note or category, the transaction is added by itself.")
    val books = App.books
    val hits = remember(books, p) { books.data.bookings.count { books.gathers(p, it) } }
    return if (hits == 0) t("No transaction fits so far, new ones are added by themselves.") else t("Fits {transactions}, new ones are added by themselves.", "transactions" to count(hits))
}

/** Puts bookings into a collection. Those from its days come first, a search finds the rest. */
@Composable
fun CollectWindow(id: String) {
    val session = App.session
    val books = App.books
    val project = lasting(books.data.projects.find { it.id == id }) ?: return
    var find by rememberSaveable { mutableStateOf("") }
    val list = remember(books, project, find) { books.offeredFor(project, find) }
    val inside = remember(books, id) { books.collected(id).size }
    val sum = "sum" to money(books.costOf(id))
    SheetFrame(
        project.name,
        steady = true,
        foot = { Btn(t("Done"), GlimGlyphs.check, main = true) { session.close() } },
        list = {
            items(list, key = { it.id }) { CollectRow(it, id) }
            if (list.isEmpty()) item { Empty(if (find.isBlank()) t("There were no transactions on these days.") else t("Nothing found for “{search}”.", "search" to find.trim())) }
        },
    ) {
        SearchField(t("Search transactions"), find, hint = t("Name, note or category")) { find = it }
        val said = if (find.isBlank()) plural(inside, "From these days. 1 transaction is in the collection, for {sum}.", "From these days. {n} transactions are in the collection, for {sum}.", sum)
        else plural(inside, "From all transactions. 1 is in the collection, for {sum}.", "From all transactions. {n} are in the collection, for {sum}.", sum)
        Aside(said, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
    }
}

@Composable
private fun CollectRow(b: Booking, into: String) {
    val session = App.session
    val on = b.project == into
    val other = if (on) null else App.books.data.projects.find { it.id == b.project }
    val day = shortDay(b.day)
    SwitchRow(nameOf(b), on, if (other == null) day else "$day, ${t("in {collection} so far", "collection" to other.name)}", tile = { BookingTile(b) }, value = signed(b.amount)) {
        session.run { session.tell(command("patchBooking", "id" to b.id, "project" to if (on) "" else into)) }
    }
}
