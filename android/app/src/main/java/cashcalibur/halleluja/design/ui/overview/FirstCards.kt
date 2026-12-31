package cashcalibur.halleluja.design.ui.overview

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.toCategory
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.coming
import cashcalibur.halleluja.design.logic.doubts
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.headline
import cashcalibur.halleluja.design.logic.monthRange
import cashcalibur.halleluja.design.logic.noticed
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.signed
import cashcalibur.halleluja.design.logic.windowOf
import cashcalibur.halleluja.design.logic.worthLine
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.IconBtn
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Ring
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.Spark
import cashcalibur.halleluja.design.ui.accounts.AccountPocket
import cashcalibur.halleluja.design.ui.flushEnd
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimPictures
import io.github.junkerderprovinz.glimstone.GlimTheme
import kotlinx.serialization.json.JsonObject

private val CARD_SIDE = 20.dp

/** Lets a strip run to the edges of its card. */
private fun Modifier.toCardEdges() = layout { measurable, constraints ->
    val side = CARD_SIDE.roundToPx()
    val wide = constraints.maxWidth + side * 2
    val placeable = measurable.measure(constraints.copy(minWidth = wide, maxWidth = wide))
    layout(constraints.maxWidth, placeable.height) { placeable.place(-side, 0) }
}

@Composable
internal fun WorthCard() = Card(t("My net worth"), place = 0) {
    val session = App.session
    val books = App.books
    if (books.active.isEmpty()) {
        Empty(GlimPictures.emptyConnections, t("No account connected yet")) { Btn(t("Add an account"), GlimGlyphs.add) { session.open(Sheet.Connect()) } }
        return@Card
    }
    Lead(t("My net worth"), books.worth, listOf(books.worthLine) + books.doubts(books.active), { session.view.go(Page.Accounts) }) {
        if (books.worth > 0 && books.data.worth.isNotEmpty()) Spark((books.data.worth.map { it.value } + books.worth).map(Long::toDouble), Modifier.padding(top = GlimMetrics.space5))
    }
    Row(
        Modifier.padding(top = GlimMetrics.space6).toCardEdges().horizontalScroll(rememberScrollState()).padding(start = CARD_SIDE, end = CARD_SIDE, top = 4.dp, bottom = 6.dp).height(IntrinsicSize.Min),
        Arrangement.spacedBy(10.dp),
    ) { for (a in books.active) AccountPocket(a) }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun KiCard() = Card(t("Your AI"), place = 4) {
    val session = App.session
    val books = App.books
    val ki = books.data.ki
    val seen = session.prefs.seen
    if (ki.review) Said(books.headline())
    val finds = remember(books, session.prefs) { books.noticed(session.prefs) }
    if (finds.isNotEmpty()) {
        Rows(Modifier.padding(top = GlimMetrics.space4)) {
            for (find in finds) {
                ListRow(find.name, sub = find.sub, tile = { ArtTile(find.art) }, end = {
                    IconBtn(t("Hide {name}", "name" to find.name), GlimGlyphs.close, Modifier.flushEnd(14.dp), 14.dp) { session.run { session.prefer(JsonObject(mapOf("seen" to jsonOf(seen + find.id)))) } }
                }) { session.open(find.to) }
            }
        }
    }
    FlowRow(
        Modifier.fillMaxWidth().padding(top = GlimMetrics.space6),
        Arrangement.spacedBy(GlimMetrics.space4, Alignment.End),
        Arrangement.spacedBy(GlimMetrics.space4),
    ) {
        if (ki.review) Btn(t("Tell me more"), Glyphs.pie) { session.open(Sheet.KiMonth(Now.month)) }
        if (ki.ask) Btn(t("Ask something"), Glyphs.ki) { session.view.go(Page.Questions) }
    }
}

private val RING_ROOM = 92.dp

@Composable
internal fun LimitsCard() = Card(t("Spending limits"), place = 1) {
    val session = App.session
    val limited = App.books.data.categories.filter { (it.limit ?: 0) > 0 }
    if (limited.isEmpty()) {
        Empty(GlimPictures.empty, t("No limit set yet")) { Btn(t("Go to Insights"), Glyphs.pie) { session.view.go(Page.Insights) } }
        return@Card
    }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val columns = ((maxWidth + 4.dp) / (RING_ROOM + 4.dp)).toInt().coerceIn(1, limited.size)
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (line in limited.chunked(columns)) {
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    for (c in line) Box(Modifier.weight(1f)) { LimitRing(c) }
                    repeat(columns - line.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

@Composable
private fun LimitRing(c: Category) {
    val session = App.session
    val limit = c.limit ?: return
    val left = limit - App.books.spentOn(c.name, Now.month)
    val over = left < 0
    val said = if (over) t("{sum} over", "sum" to euros(-left)) else t("{sum} left", "sum" to euros(left))
    Column(
        Modifier.fillMaxWidth().tap(name = "${named(c.name)}, $said") { session.toCategory(c.name, monthRange(Now.month)) }.clearAndSetSemantics {}.padding(vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Ring(1 - left / limit.toDouble(), c.name, over)
        Words(named(c.name), 13, Modifier.padding(top = 6.dp), color = GlimTheme.colors.stoneText)
        Words(said, 13, color = if (over) GlimTheme.colors.statusFailText else GlimTheme.colors.stoneTextSub)
    }
}

@Composable
internal fun ComingCard() {
    val session = App.session
    val books = App.books
    val day = "day" to shortDay(books.payday.day)
    Card(if (books.paid) t("Until payday on {day}", day) else t("Until the month ends on {day}", day), place = 3) {
        Rows {
            for (b in books.coming) {
                val (category, sub) = books.placeOf(b)
                ListRow(b.name, sub = books.dayOf(b), tile = { CategoryTile(category, sub) }, value = signed(b.amount)) { session.open(books.windowOf(b)) }
            }
        }
    }
}
