package cashcalibur.halleluja.design.ui.insights

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.data.showBookings
import cashcalibur.halleluja.design.logic.Filter
import cashcalibur.halleluja.design.logic.Gathered
import cashcalibur.halleluja.design.logic.NO_CATEGORY
import cashcalibur.halleluja.design.logic.count
import cashcalibur.halleluja.design.logic.gathered
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.ownRange
import cashcalibur.halleluja.design.logic.signed
import cashcalibur.halleluja.design.logic.taxYears
import cashcalibur.halleluja.design.logic.usualTaxYear
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.IconBtn
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.Shut
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberDownload
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimType

@Composable
fun TaxWindow() {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    val download = rememberDownload()
    val years = books.taxYears
    var year by rememberSaveable { mutableStateOf(books.usualTaxYear) }
    val list = remember(books, year) { books.gathered(year) }
    SheetFrame(
        t("For your tax return"),
        if (list.isEmpty()) null else t("The folder holds the list, the totals and all attached receipts."),
        steady = true,
        at = year,
        foot = {
            Shut()
            Btn(t("Download"), GlimGlyphs.download, main = true, enabled = !busy.on && list.isNotEmpty(), busy = busy.on) { session.run { busy.run { download("tax.zip?year=$year", "GET") } } }
        },
    ) {
        YearSteps(year, years) { year = it }
        if (list.isEmpty()) Said(t("There's nothing for {year} yet. Switch on “For your tax return” for a category or a transaction, and I'll gather it here.", "year" to year))
        Rows { for (g in list) GatheredRow(g) { session.showBookings(Filter(category = g.category ?: NO_CATEGORY, tax = true, range = ownRange("$year-01-01", "$year-12-31"))) } }
    }
}

/** One year back or forth among those that have bookings. */
@Composable
private fun YearSteps(year: String, years: List<String>, onPick: (String) -> Unit) = Row(Modifier.fillMaxWidth(), Arrangement.Center, Alignment.CenterVertically) {
    val at = years.indexOf(year)
    val (before, after) = years.getOrNull(at - 1) to years.getOrNull(at + 1)
    IconBtn(t("Previous year"), GlimGlyphs.back, size = 18.dp, enabled = before != null) { onPick(before!!) }
    Figure(year, Modifier.widthIn(min = 136.dp).semantics { liveRegion = LiveRegionMode.Polite }, 15.sp, GlimType.strong, align = TextAlign.Center)
    IconBtn(t("Next year"), GlimGlyphs.forward, size = 18.dp, enabled = after != null) { onPick(after!!) }
}

@Composable
private fun GatheredRow(g: Gathered, onClick: () -> Unit) {
    val receipts = if (g.receipts == 0) t("no receipts") else plural(g.receipts, "1 receipt", "{n} receipts")
    ListRow(
        named(g.category ?: NO_CATEGORY),
        sub = "${count(g.count)}, $receipts",
        value = if (App.books.kindOf(g.category) == Kind.In) signed(g.sum) else money(-g.sum),
        tile = { CategoryTile(g.category) },
        onClick = onClick,
    )
}
