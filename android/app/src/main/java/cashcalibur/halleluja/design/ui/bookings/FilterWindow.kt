package cashcalibur.halleluja.design.ui.bookings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.logic.Filter
import cashcalibur.halleluja.design.logic.NO_CATEGORY
import cashcalibur.halleluja.design.logic.Range
import cashcalibur.halleluja.design.logic.Reach
import cashcalibur.halleluja.design.logic.Stretch
import cashcalibur.halleluja.design.logic.WHOLE
import cashcalibur.halleluja.design.logic.label
import cashcalibur.halleluja.design.logic.latest
import cashcalibur.halleluja.design.logic.stretchOf
import cashcalibur.halleluja.design.logic.stretched
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Cap
import cashcalibur.halleluja.design.ui.Chip
import cashcalibur.halleluja.design.ui.MonthPick
import cashcalibur.halleluja.design.ui.Option
import cashcalibur.halleluja.design.ui.Picture
import cashcalibur.halleluja.design.ui.RangeWheels
import cashcalibur.halleluja.design.ui.Select
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.tintOf
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.put

@Composable
fun FilterWindow() {
    val session = App.session
    val view = session.view
    val books = App.books
    val filter = view.listing.filter
    // The running month is also a choice of its own, so the filter alone does not tell that one month is being picked.
    var single by rememberSaveable { mutableStateOf(stretchOf(filter) == Stretch.One) }
    val stretch = if (single) Stretch.One else stretchOf(filter)
    val covered = remember(books) { books.data.bookings.any(books::isGuaranteed) }
    val taxed = remember(books) { books.data.bookings.any(books::countsForTax) }
    fun put(f: Filter) {
        view.listing = view.listing.copy(filter = f)
    }
    SheetFrame(
        t("Filter"),
        foot = {
            Btn(t("Show everything"), GlimGlyphs.undo) {
                view.listing = view.listing.copy(filter = Filter.NONE, off = emptySet())
                session.close()
            }
            Btn(t("Done"), GlimGlyphs.check, main = true) { session.close() }
        },
    ) {
        Cap(t("Period"))
        Select(t("Period"), Stretch.entries.map { Option(it, it.label, GlimGlyphs.calendar) }, stretch) {
            single = it == Stretch.One
            put(books.stretched(filter, it))
        }
        if (single && filter.month != null) MonthPick(filter.month, first = books.history.first()) { put(filter.copy(month = it, range = null)) }
        if (stretch == Stretch.Own && filter.range != null) RangeWheels(filter.range.from, filter.range.to, last = books.latest) { from, to -> put(filter.copy(month = null, range = Range(Reach.Own, from, to))) }
        Cap(t("Category"))
        val all = Option<String?>(null, t("All"), GlimGlyphs.viewList)
        Select(t("Category"), listOf(all) + books.data.categories.map { pictured(it.name, it.art, it.hue) } + pictured(NO_CATEGORY, "z-fragezeichen", null), filter.category) { put(filter.copy(category = it, sub = null)) }
        val inside = books.category(filter.category)
        if (inside != null && inside.subs.isNotEmpty()) {
            Cap(t("Subcategory"))
            Select(t("Subcategory"), listOf(all) + inside.subs.map { pictured(it.name, it.art ?: inside.art, inside.hue) } + pictured(WHOLE, inside.art, inside.hue), filter.sub) { put(filter.copy(sub = it)) }
        }
        if (covered || taxed) {
            Cap(t("Show only"))
            Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) {
                if (covered) Chip(t("With a warranty"), filter.guarantee) { put(filter.copy(guarantee = !filter.guarantee)) }
                if (taxed) Chip(t("For your tax return"), filter.tax) { put(filter.copy(tax = !filter.tax)) }
            }
        }
    }
}

private fun pictured(name: String, art: String?, hue: JsonPrimitive?) =
    Option<String?>(name, named(name), picture = { Picture(art, Modifier.size(24.dp), named(name), hue?.let { tintOf(it) }, 13.sp) })
