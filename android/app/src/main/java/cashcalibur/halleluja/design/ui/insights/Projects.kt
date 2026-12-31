package cashcalibur.halleluja.design.ui.insights

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Project
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.collected
import cashcalibur.halleluja.design.logic.costOf
import cashcalibur.halleluja.design.logic.costsOf
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.exact
import cashcalibur.halleluja.design.logic.isOn
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.newestProjects
import cashcalibur.halleluja.design.logic.projectLine
import cashcalibur.halleluja.design.logic.relativeDay
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.spell
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Aside
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.Bar
import cashcalibur.halleluja.design.ui.Blank
import cashcalibur.halleluja.design.ui.BookingRow
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Hero
import cashcalibur.halleluja.design.ui.HeroBar
import cashcalibur.halleluja.design.ui.HeroLine
import cashcalibur.halleluja.design.ui.Limited
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Nothing
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.Portrait
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.ThingRow
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.tintOf
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.parts
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import kotlinx.serialization.json.put

@Composable
fun ProjectRow(p: Project) {
    val session = App.session
    val cost = App.books.costOf(p.id)
    ThingRow(
        p.art,
        p.name,
        euros(cost),
        sub = if (p.isOn) t("runs until {day}", "day" to shortDay(p.to)) else spell(p.from, p.to),
        under = p.budget?.let { t("of {sum}", "sum" to exact(it)) },
        share = p.budget?.let { cost.toDouble() / it },
        over = p.budget != null && cost > p.budget,
    ) { session.view.go(Page.Collections, p.id) }
}

@Composable
fun ProjectsPage() = Paged {
    val session = App.session
    val list = App.books.newestProjects
    if (list.isEmpty()) {
        Blank(t("What did it all cost in the end?"), t("Collect the transactions of a trip, a party or a renovation in one place. They keep their category."), { Portrait("reisen") }) {
            Btn(t("Create a collection"), GlimGlyphs.add, main = true) { session.open(Sheet.ProjectEdit()) }
        }
    } else {
        Card(t("So far"), t("Here you can see what something cost in total, across all categories."), place = 2) {
            Rows { for (p in list) ProjectRow(p) }
        }
    }
}

@Composable
fun ProjectPage(id: String) = Paged {
    val project = App.books.data.projects.find { it.id == id }
    if (project == null) Nothing(t("This collection doesn't exist.")) else Collected(project)
}

@Composable
private fun Collected(p: Project) {
    val session = App.session
    val books = App.books
    val list = remember(books, p.id) { books.collected(p.id) }
    val parts = remember(books, p.id) { books.costsOf(p.id) }
    val cost = remember(books, p.id) { books.costOf(p.id) }
    Portrait(p.art, p.name)
    Hero(spell(p.from, p.to), money(cost)) {
        HeroLine(books.projectLine(p))
        if (p.budget != null) HeroBar(cost.toDouble() / p.budget, over = cost > p.budget)
    }
    val collect = @Composable { Btn(t("Collect transactions"), GlimGlyphs.add, main = true, wide = true) { session.open(Sheet.Collect(p.id)) } }
    if (p.theirs) {
        collect()
        Aside(t("Only whoever created this collection can change it."))
    } else {
        Halves(collect) { Btn(t("Edit"), GlimGlyphs.pencil, wide = true) { session.open(Sheet.ProjectEdit(p.id)) } }
    }
    if (parts.size > 1) {
        Card(t("Expenses"), place = 1) {
            Rows {
                for (part in parts) {
                    ListRow(named(part.name!!), value = euros(part.sum), tile = { CategoryTile(part.name) }, below = {
                        Bar(part.sum.toDouble() / parts[0].sum, Modifier.padding(top = 7.dp), books.category(part.name)?.let { tintOf(it.hue) })
                    })
                }
            }
        }
    }
    Card(t("Transactions"), place = 0) {
        Limited(list, t("Show all"), first = 8) { BookingRow(it, relativeDay(it.day)) }
        if (list.isEmpty()) Empty(t("Nothing collected yet."))
    }
}

/** The step in a booking's window that says which collection it belongs to. */
@Composable
fun projectStep(b: Booking, onDone: () -> Unit): FrameParts {
    val session = App.session
    val busy = rememberBusy()
    fun put(project: String) {
        if (busy.on) return
        session.run { busy.run { if (session.tell(command("patchBooking", "id" to b.id, "project" to project))) onDone() } }
    }
    return FrameParts(nameOf(b), at = "project", back = onDone, foot = { BackBtn(onDone) }) {
        Said(t("What does {name} belong to? The category stays as it is.", "name" to nameOf(b)))
        Rows {
            for (p in App.books.newestProjects) ListRow(p.name, sub = spell(p.from, p.to), tile = { ArtTile(p.art) }, picked = p.id == b.project, plain = true) { put(p.id) }
            if (!b.project.isNullOrEmpty()) ListRow(t("Belongs to none of these"), tile = { ArtTile("z-kiste") }, plain = true) { put("") }
        }
        Btn(t("New collection"), GlimGlyphs.add, wide = true) { session.open(Sheet.ProjectEdit()) }
    }
}
