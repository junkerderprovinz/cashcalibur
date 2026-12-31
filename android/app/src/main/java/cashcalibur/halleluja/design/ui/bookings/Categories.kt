package cashcalibur.halleluja.design.ui.bookings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Hit
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Entry
import cashcalibur.halleluja.design.logic.asTyped
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.exact
import cashcalibur.halleluja.design.logic.fittingSaid
import cashcalibur.halleluja.design.logic.sortIn
import cashcalibur.halleluja.design.logic.toCents
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.AmountInput
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.CARD_GAP
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Drop
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SaveFoot
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.people.lasting
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimEmptyState
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimPictures
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.put

/** The page of the settings with the categories. */
@Composable
fun Categories() = Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(CARD_GAP)) {
    val session = App.session
    val all = App.books.data.categories
    val busy = rememberBusy()
    val more = App.phone.catalog.optional.filter { o -> all.none { it.name == o.name || it.name == named(o.name) } }
    val own = all.filter { it.kind == null }
    fun add(entry: Entry) = session.run {
        busy.run { if (session.tell(command("addCategories", "categories" to listOf(WIRE.encodeToJsonElement(entry.category))))) session.say(t("{name} has been added.", "name" to named(entry.name))) }
    }
    Card(t("Your categories"), place = 1) { if (own.isEmpty()) GlimEmptyState(t("No categories yet."), art = GlimPictures.empty, nested = true) else CategoryRows(own) }
    if (more.isNotEmpty()) {
        Card(t("You can add these"), place = 2) {
            Rows { for (o in more) ListRow(named(o.name), tile = { ArtTile(o.art) }, end = { Btn(t("Add|a category"), GlimGlyphs.add, enabled = !busy.on) { add(o) } }) }
        }
    }
    Card(t("Income|all of it"), place = 3) { CategoryRows(all.filter { it.kind == Kind.In }) }
    Card(t("Everything else"), place = 5) { CategoryRows(all.filter { it.kind == Kind.Save || it.kind == Kind.Move }) }
    Btn(t("New category"), GlimGlyphs.add, main = true, wide = true) { session.open(Sheet.CategoryEdit()) }
}

@Composable
private fun CategoryRows(list: List<Category>) = Rows {
    val session = App.session
    for (c in list) ListRow(named(c.name), value = c.limit?.let(::exact), under = c.limit?.let { t("a month") }, tile = { CategoryTile(c.name) }) { session.open(Sheet.CategoryEdit(c.id)) }
}

/** What the assistant would put into a new or changed category. Nothing moves before the yes. */
@Composable
fun SortInWindow(id: String, hits: List<Hit>) {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    val name = named(lasting(books.data.categories.find { it.id == id })?.name ?: return)
    var off by rememberSaveable(stateSaver = formSaver<Set<String>>()) { mutableStateOf(emptySet()) }
    val on = hits.filter { it.name !in off }
    val n = on.sumOf { it.count }
    fun take() = session.run {
        busy.run {
            if (!session.tell(sortIn(on))) return@run
            session.close()
            session.sayDone(plural(n, "1 transaction is now in {place}.", "{n} transactions are now in {place}.", "place" to name))
        }
    }
    SheetFrame(
        t("Does this fit {category}?", "category" to name),
        foot = {
            Btn(t("Not now"), GlimGlyphs.close) {
                session.close()
                session.say(t("{name} has been saved.", "name" to name))
            }
            Btn(t("Move {n}", "n" to n), GlimGlyphs.check, main = true, enabled = n > 0 && !busy.on, busy = busy.on) { take() }
        },
    ) {
        Said(t("Your AI has gone through the transactions once more."))
        Rows { for (h in hits) SwitchRow(h.name, h.name !in off, fittingSaid(h)) { off = if (it) off - h.name else off + h.name } }
    }
}

@Composable
fun LimitWindow(id: String) {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    val c = lasting(books.data.categories.find { it.id == id }) ?: return
    val name = named(c.name)
    var typed by rememberSaveable { mutableStateOf(c.limit?.let(::asTyped).orEmpty()) }
    val cents = toCents(typed) ?: 0
    fun put(limit: Long?) = session.run {
        busy.run {
            if (!session.tell(command("limit", "category" to c.name, "limit" to limit))) return@run
            session.close()
            session.say(if (limit == null) t("{name} no longer has a limit.", "name" to name) else t("{name}: {amount} a month at most.", "name" to name, "amount" to exact(limit)))
        }
    }
    SheetFrame(
        name,
        foot = {
            if (c.limit != null) Drop(t("Remove"), t("Really remove?"), enabled = !busy.on) { put(null) }
            SaveFoot(enabled = cents > 0 && !busy.on, busy = busy.on) { put(cents) }
        },
    ) {
        AmountInput(t("Monthly limit"), typed, placeholder = "0") { typed = it }
        val usual = books.usual(c.name)
        Said(if (usual == null) t("a month at most") else t("a month at most, usually it is about {amount}", "amount" to euros(usual)), Modifier.fillMaxWidth(), TextAlign.Center)
    }
}
