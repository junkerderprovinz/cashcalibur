package cashcalibur.halleluja.design.ui.bookings

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Filter
import cashcalibur.halleluja.design.logic.Listing
import cashcalibur.halleluja.design.logic.NO_CATEGORY
import cashcalibur.halleluja.design.logic.choice
import cashcalibur.halleluja.design.logic.marks
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.nothingSaid
import cashcalibur.halleluja.design.logic.relativeDay
import cashcalibur.halleluja.design.logic.sumSaid
import cashcalibur.halleluja.design.logic.turned
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.BookingRow
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.CARD_GAP
import cashcalibur.halleluja.design.ui.DropChip
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.IconBtn
import cashcalibur.halleluja.design.ui.Nothing
import cashcalibur.halleluja.design.ui.PagedList
import cashcalibur.halleluja.design.ui.SearchField
import cashcalibur.halleluja.design.ui.accounts.AccountChip
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimEmptyState
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimPictures
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType

private val SIDE = 12.dp

/** The bookings of the accounts that are switched on, newest first. Holding one starts to mark several. */
@Composable
fun BookingsPage() {
    val session = App.session
    val books = App.books
    val list = session.view.listing
    val listed = remember(books, list) { books.listed(list) }
    val days = remember(listed) { listed.groupBy { it.day } }
    val months = remember(listed) { listed.groupBy { it.day.take(7) } }
    PagedList {
        item("accounts") { Strip(list) }
        item("search") { Finder(list) }
        if (list.filter.category == NO_CATEGORY && books.suggested.isNotEmpty()) {
            item("suggestions") { Btn(t("Show suggestions from your AI"), Glyphs.ki, main = true, wide = true) { session.open(Sheet.Suggestions) } }
        }
        var month = ""
        for ((day, bookings) in days) {
            val opens = day.take(7) != month && list.find.isBlank()
            month = day.take(7)
            if (opens) item("month $month", "month") { MonthHead(day.take(7), books.sumSaid(list.filter, months.getValue(day.take(7)))) }
            item("day $day", "day") { DayHead(day, if (opens) GlimMetrics.space3 else GlimMetrics.space8) }
            items(bookings, { it.id }, { "booking" }) { b -> Box(Modifier.padding(horizontal = GlimMetrics.space4)) { BookingRow(b, pickable = true) } }
        }
        if (listed.isEmpty()) {
            item("nothing") {
                if (books.data.bookings.isEmpty()) GlimEmptyState(t("There are no transactions here yet."), Modifier.padding(top = CARD_GAP), GlimPictures.empty) else Nothing(books.nothingSaid(list))
            }
        }
    }
}

@Composable
private fun MonthHead(month: String, sum: String) = Row(
    Modifier.fillMaxWidth().padding(top = 26.dp, bottom = GlimMetrics.space1).semantics(mergeDescendants = true) { heading() },
    Arrangement.SpaceBetween,
) {
    BasicText(monthName(month), Modifier.alignByBaseline(), glimType(17.sp, GlimType.TRACKING_TITLE, GlimType.strong, GlimTheme.colors.stoneText).copy(lineHeight = 24.sp))
    Figure(sum, Modifier.alignByBaseline(), color = GlimTheme.colors.stoneTextSub)
}

@Composable
private fun DayHead(day: String, above: Dp) =
    GlimText(relativeDay(day), Modifier.padding(top = above, bottom = GlimMetrics.space2).semantics { heading() }, GlimTextStep.Subline, GlimType.medium, GlimTheme.colors.stoneTextSub)

/** The strip reaches to the edges of the screen, so that an account slides out of sight there and not before. */
private fun Modifier.overSides(): Modifier = layout { measurable, constraints ->
    val wide = constraints.maxWidth + SIDE.roundToPx() * 2
    val placeable = measurable.measure(constraints.copy(minWidth = wide, maxWidth = wide))
    layout(constraints.maxWidth, placeable.height) { placeable.place(-SIDE.roundToPx(), 0) }
}

@Composable
private fun Strip(list: Listing) {
    val view = App.session.view
    val books = App.books
    val shelved = books.data.accounts.filter { it.archived }
    val label = t("Accounts")
    Row(
        Modifier
            .overSides()
            .semantics { contentDescription = label }
            .horizontalScroll(rememberScrollState())
            .padding(start = SIDE, end = SIDE, top = GlimMetrics.space2, bottom = GlimMetrics.space9)
            .height(IntrinsicSize.Min),
        Arrangement.spacedBy(GlimMetrics.space5),
    ) {
        for (a in books.choice(list)) AccountChip(a, a.id !in list.off) { view.listing = list.copy(off = list.off.toList().turned(a.id).toSet()) }
        if (shelved.isNotEmpty()) Archive(list.archive) { view.listing = list.copy(archive = !list.archive, off = list.off - shelved.map { it.id }.toSet()) }
    }
}

@Composable
private fun Archive(on: Boolean, onClick: () -> Unit) {
    val c = GlimTheme.colors
    Column(
        Modifier
            .width(104.dp)
            .fillMaxHeight()
            .heightIn(min = 96.dp)
            .tap(onClick = onClick)
            .glimSurface(c.stoneSurface, glimOutline(c.shape.card), GlimTheme.lighting.raised)
            .padding(GlimMetrics.space6),
        Arrangement.spacedBy(GlimMetrics.space3, Alignment.CenterVertically),
        Alignment.CenterHorizontally,
    ) {
        ArtTile("z-kiste")
        GlimText(if (on) t("Hide") else t("Archive"), weight = GlimType.medium)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Finder(list: Listing) = Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space5)) {
    val session = App.session
    val view = session.view
    Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) {
        SearchField(t("Search transactions"), list.find, Modifier.weight(1f), t("Name, note or amount")) { view.listing = view.listing.copy(find = it) }
        IconBtn(t("Filter"), GlimGlyphs.filter, size = 18.dp, boxed = true) { session.open(Sheet.Filter) }
    }
    if (list.filter.active) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space4), verticalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) {
            for ((name, rest) in list.filter.marks) DropChip(name, t("Remove the filter {name}", "name" to name)) { view.listing = view.listing.copy(filter = rest) }
        }
    }
}
