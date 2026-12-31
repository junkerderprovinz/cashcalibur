package cashcalibur.halleluja.design.ui.bookings

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.Spot
import cashcalibur.halleluja.design.logic.CategoryForm
import cashcalibur.halleluja.design.logic.Gone
import cashcalibur.halleluja.design.logic.Place
import cashcalibur.halleluja.design.logic.artOf
import cashcalibur.halleluja.design.logic.draftOf
import cashcalibur.halleluja.design.logic.filled
import cashcalibur.halleluja.design.logic.formOf
import cashcalibur.halleluja.design.logic.goneSaid
import cashcalibur.halleluja.design.logic.hasTwins
import cashcalibur.halleluja.design.logic.hitsIn
import cashcalibur.halleluja.design.logic.isTaken
import cashcalibur.halleluja.design.logic.onlyChanges
import cashcalibur.halleluja.design.logic.toCents
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Drop
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.PickButton
import cashcalibur.halleluja.design.ui.PickGrid
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.SaveFoot
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.Typing
import cashcalibur.halleluja.design.ui.artParts
import cashcalibur.halleluja.design.ui.people.lasting
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.tintOf
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonObject

private enum class CategoryStep { Form, Tax, Art, Away, Into, Sorting }

/** Changes a category or creates one. With [assign] the new one takes that booking and all that are like it. */
@Composable
fun CategoryWindow(id: String?, assign: String?) {
    val session = App.session
    val books = App.books
    val catalog = App.phone.catalog
    val busy = rememberBusy()

    /** The name a new one was sent under while nobody knows whether it arrived. What carries it by then came from here. */
    var sent: String? by rememberSaveable { mutableStateOf(null) }
    val now = if (id == null) books.category(sent) else lasting(books.data.categories.find { it.id == id }, busy.on) ?: return
    val opened = rememberSaveable(saver = formSaver<CategoryForm>()) { books.formOf(now) }
    var form by rememberSaveable(stateSaver = formSaver<CategoryForm>()) { mutableStateOf(opened) }
    var step by rememberSaveable { mutableStateOf(CategoryStep.Form) }

    /** The subcategory that gets another picture, or null for the category itself. */
    var target: Int? by rememberSaveable { mutableStateOf(null) }
    val home = { step = CategoryStep.Form }
    val fixed = id != null && (now?.kind == Kind.In || now?.kind == Kind.Move)
    val sorts = books.data.ki.on && books.data.ki.sort
    val mine = remember(books, now?.name) { if (id == null) emptyList() else books.data.bookings.filter { it.category == now?.name } }
    fun saved(name: String) {
        session.close()
        session.say(if (id == null) t("{name} has been created.", "name" to named(name)) else t("{name} has been saved.", "name" to named(name)))
    }

    suspend fun save() {
        val before = catalog.draftOf(opened)
        val typed = catalog.draftOf(form)
        val draft = if (id == null || now == null) typed else onlyChanges(before, typed, draftOf(now))
        val dropped = before.subs.map { it.name }.filter { name -> form.subs.filled.none { it.was == name } }
        val command = command("putCategory", "was" to now?.name, "category" to WIRE.encodeToJsonElement(draft), "dropped" to dropped)
        session.attempt {
            try {
                session.act(command)
            } catch (e: Refused) {
                if (e.code == Refused.OFFLINE) sent = draft.name
                throw e
            }
        } ?: return
        if (assign != null && session.books.booking(assign) != null) {
            session.sortBooking(assign, Place(draft.name), always = true)
            session.open(Sheet.BookingCard(assign))
            return
        }
        if (!sorts || fixed) return saved(draft.name)
        step = CategoryStep.Sorting
        val hits = try {
            hitsIn(session.server.ask("POST", "ki/fitting", jsonOf(mapOf("name" to draft.name, "words" to draft.words, "subs" to draft.subs.map { it.name })).jsonObject))
        } catch (e: Refused) {
            emptyList()
        }
        if (session.view.sheet != Sheet.CategoryEdit(id, assign)) return
        val there = session.books.category(draft.name)?.id
        if (hits.isEmpty() || there == null) saved(draft.name) else session.open(Sheet.SortIn(there, hits))
    }

    /** Deletes it and puts its bookings into [to]. With [anew] the assistant finds a place for each of them. */
    fun drop(name: String, to: Place?, anew: Boolean = false) = session.run {
        if (busy.on) return@run
        busy.run {
            val target = if (anew) "auto" else to?.let { WIRE.encodeToJsonElement(it) }
            val gone = session.attempt { WIRE.decodeFromJsonElement<Gone>(session.act(command("deleteCategory", "name" to name, "to" to target))) } ?: return@run
            session.close()
            if (session.view.here == Spot(Page.Category, name)) session.view.go(Page.Insights)
            session.sayDone(goneSaid(name, gone, to, anew))
        }
    }
    val title = form.name.trim()
    val parts = when (step) {
        CategoryStep.Form -> FrameParts(
            if (id == null) t("New category") else t("Edit category"),
            at = "form",
            foot = {
                if (id != null && now != null && !fixed) {
                    Drop(ask = t("Really delete?").takeIf { mine.isEmpty() }, enabled = !busy.on) { if (mine.isEmpty()) drop(now.name, null) else step = CategoryStep.Away }
                }
                // While it is being saved, the category itself already carries the name.
                val ready = title.isNotEmpty() && !busy.on && !books.isTaken(title, now?.id) && !form.subs.hasTwins && toCents(form.limit) != null
                SaveFoot(if (id == null) t("Create") else t("Save"), if (id == null) GlimGlyphs.check else GlimGlyphs.save, ready, busy.on) { session.run { busy.run { save() } } }
            },
        ) {
            CategoryFields(form, now?.kind.takeIf { id != null }, taken = !busy.on && books.isTaken(title, now?.id), uses = { sub -> mine.count { it.sub == sub } }, { form = it }, { step = CategoryStep.Tax }) {
                target = it
                step = CategoryStep.Art
            }
        }
        CategoryStep.Art -> {
            val part = form.subs.find { it.key == target }
            artParts(if (part == null) catalog.artOf(form) else catalog.artOf(part), home) { art ->
                form = if (part == null) form.copy(art = art, guessed = false) else form.changed(part.key) { it.copy(art = art, guessed = false) }
                home()
            }
        }
        CategoryStep.Tax -> taxStep(form, home) { form = it }
        CategoryStep.Away -> FrameParts(plural(mine.size, "Where should the transaction go?", "Where should the {n} transactions go?"), at = "away", back = home, foot = { BackBtn(home) }) {
            val name = now?.name ?: return@FrameParts
            Rows {
                if (sorts) ListRow(t("Let the AI sort them again"), sub = t("into your other categories"), tile = { ArtTile("c-ki") }) { drop(name, null, anew = true) }
                ListRow(t("Into another category"), tile = { ArtTile("tausch") }) { step = CategoryStep.Into }
                ListRow(t("Leave without a category"), tile = { ArtTile("z-fragezeichen") }) { drop(name, null) }
            }
        }
        CategoryStep.Into -> {
            val back = { step = CategoryStep.Away }
            FrameParts(t("Where should it go?"), at = "into", back = back, foot = { BackBtn(back) }) {
                PickGrid {
                    for (c in books.data.categories) {
                        if (c.name == now?.name || (c.kind != null && c.kind != Kind.Save)) continue
                        PickButton(named(c.name), false, onClick = { now?.let { drop(it.name, Place(c.name)) } }) { CategoryTile(c.name, big = true) }
                    }
                }
            }
        }
        CategoryStep.Sorting -> FrameParts(t("Does this fit {category}?", "category" to title), at = "sorting", foot = { Btn(t("Not now"), GlimGlyphs.close) { saved(title) } }) { Typing() }
    }
    SheetFrame(parts)
}

@Composable
private fun taxStep(form: CategoryForm, home: () -> Unit, onChange: (CategoryForm) -> Unit) = FrameParts(
    t("For your tax return"),
    at = "tax",
    back = home,
    foot = { Btn(t("Done"), GlimGlyphs.check, main = true, onClick = home) },
) {
    val catalog = App.phone.catalog
    val name = form.name.trim()
    Rows {
        SwitchRow(if (name.isEmpty()) t("Everything in this category") else t("Everything in {category}", "category" to name), form.tax, tile = { ArtTile(catalog.artOf(form), letter = name) }) { onChange(form.copy(tax = it)) }
        for (s in form.subs.filled) SwitchRow(s.name, form.tax || s.tax, tile = { ArtTile(catalog.artOf(s), letter = s.name, tint = tintOf(form.hue)) }) { onChange(form.gathering(s.key, it)) }
    }
}
