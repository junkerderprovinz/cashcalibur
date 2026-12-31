package cashcalibur.halleluja.design.ui.insights

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.showBookings
import cashcalibur.halleluja.design.logic.Part
import cashcalibur.halleluja.design.logic.Range
import cashcalibur.halleluja.design.logic.WHOLE
import cashcalibur.halleluja.design.logic.categoryLine
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.filterOf
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.relativeDay
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.whenOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Bar
import cashcalibur.halleluja.design.ui.BookingRow
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.Hero
import cashcalibur.halleluja.design.ui.HeroLine
import cashcalibur.halleluja.design.ui.Limited
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Nothing
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.Picture
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.overview.DayPick
import cashcalibur.halleluja.design.ui.overview.PeriodSelect
import cashcalibur.halleluja.design.ui.overview.monthSteps
import cashcalibur.halleluja.design.ui.overview.rememberDay
import cashcalibur.halleluja.design.ui.tintOf
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.parts
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs

@Composable
fun CategoryPage(name: String) {
    val view = App.session.view
    val books = App.books
    val id = rememberSaveable { books.category(name)?.id.orEmpty() }
    val category = books.data.categories.find { it.id == id } ?: books.category(name)
    LaunchedEffect(category?.name) { if (category != null) view.renamed(name, category.name) }
    Paged { if (category == null) Nothing(t("There's no such category.")) else CategoryView(category) }
}

@Composable
private fun CategoryView(c: Category) {
    val session = App.session
    val books = App.books
    val shown = shownDays()
    val day = rememberDay(shown)
    val until = day.upTo(shown)
    val spent = remember(books, c.name, until) { books.spentIn(c.name, until) }
    val list = remember(books, c.name, shown) { books.bookingsIn(shown).filter { it.category == c.name } }
    val counted = remember(list) { list.filter { (c.kind != null || !it.aside) && (c.kind != Kind.Move || it.amount < 0) } }
    val tint = tintOf(c.hue)
    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { Picture(c.art, Modifier.size(128.dp), named(c.name), tint, 48.sp) }
    Hero(labelOf(shown, day), money(spent), months = monthSteps(session.view.shownRange, session)) { HeroLine(books.categoryLine(c, shown, spent, day.at + 1)) }
    SpendingLine(day, counted, named(c.name), tint, c.limit, if (c.kind == Kind.In) 1 else -1) { books.spentIn(c.name, it) }
    val edit = @Composable { Btn(t("Edit"), GlimGlyphs.pencil, wide = true) { session.open(Sheet.CategoryEdit(c.name)) } }
    if (c.kind != null) {
        Halves({ PeriodSelect() }, edit)
    } else {
        PeriodSelect()
        Halves({ Btn(if (c.limit != null) t("Change limit") else t("Set a limit"), Glyphs.pie, wide = true) { session.open(Sheet.Limit(c.name)) } }, edit)
    }
    if (c.subs.isNotEmpty()) Breakdown(c, shown, tint)
    Card(t("Transactions"), place = 0) {
        if (list.isEmpty()) Empty(if (shown.running) t("Nothing this month yet.") else t("There was nothing in this period."))
        Limited(list, t("Show all"), to = { session.showBookings(filterOf(shown).copy(category = c.name)) }) { BookingRow(it, relativeDay(it.day)) }
    }
}

private fun labelOf(shown: Range, day: DayPick): String {
    if (day.isPartOf(shown)) return t("Up to {day}", "day" to shortDay(day.day))
    val name = whenOf(shown).replaceFirstChar(Char::uppercase)
    return if (shown.running) t("{when} so far", "when" to name) else name
}

/** What went to each subcategory, and to the category itself. */
@Composable
private fun Breakdown(c: Category, shown: Range, tint: Color) {
    val session = App.session
    val books = App.books
    val parts = remember(books, c, shown) { (c.subs.map { it.name } + null).map { Part(it, books.spentIn(c.name, shown, it)) }.filter { it.sum > 0 }.sortedByDescending { it.sum } }
    if (parts.isEmpty()) return
    Card(t("Breakdown"), place = 1) {
        Rows {
            for ((sub, sum) in parts) {
                ListRow(named(sub ?: WHOLE), value = euros(sum), tile = { CategoryTile(c.name, sub) }, below = { Bar(sum.toDouble() / parts[0].sum, Modifier.padding(top = 7.dp), tint) }) {
                    session.showBookings(filterOf(shown).copy(category = c.name, sub = sub ?: WHOLE))
                }
            }
        }
    }
}
