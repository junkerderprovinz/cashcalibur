package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.doubts
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.sinceThen
import cashcalibur.halleluja.design.logic.trend
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Curve
import cashcalibur.halleluja.design.ui.Hero
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.Point
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SwipePage
import cashcalibur.halleluja.design.ui.Swipes
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimEmptyState
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimPictures
import io.github.junkerderprovinz.glimstone.GlimSelector
import io.github.junkerderprovinz.glimstone.GlimSelectorItem
import io.github.junkerderprovinz.glimstone.GlimSelectorScale
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimType
import kotlin.math.min
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

private const val CARDS = "cards"
private const val LIST = "list"

/** A line under the figure of a page. */
@Composable
internal fun HeroLine(text: String) = Said(text, align = TextAlign.Center)

/** Why coins are worth something else than the sum says. */
@Composable
internal fun Doubts(of: List<Account>) {
    for (line in App.books.doubts(of)) HeroLine(line)
}

@Composable
fun WealthPage() {
    val session = App.session
    val books = App.books
    val dense = session.prefs.dense
    var older by rememberSaveable { mutableStateOf(false) }
    val shelved = books.data.accounts.filter { it.archived }
    val shown = if (older) books.active + shelved else books.active
    Paged {
        Trend()
        Row(Modifier.fillMaxWidth().heightIn(min = 44.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            GlimText(t("Accounts"), Modifier.weight(1f).semantics { heading() }, GlimTextStep.Section, GlimType.strong)
            GlimSelector(
                listOf(GlimSelectorItem(CARDS, t("Tiles"), GlimGlyphs.layoutCards), GlimSelectorItem(LIST, t("List"), GlimGlyphs.viewList)),
                if (dense) LIST else CARDS,
                { session.run { session.prefer(buildJsonObject { put("dense", it == LIST) }) } },
                label = t("View|of the accounts"),
                scale = GlimSelectorScale.Small,
            )
        }
        if (shown.isEmpty()) GlimEmptyState(t("No account connected yet"), art = GlimPictures.emptyConnections, nested = true)
        else Column(verticalArrangement = Arrangement.spacedBy(if (dense) 6.dp else 12.dp)) { for (a in shown) key(a.id) { if (dense) AccountLine(a) else AccountCard(a) } }
        if (shelved.isNotEmpty()) Btn(if (older) t("Hide the archive") else t("Archived accounts ({n})", "n" to shelved.size), GlimGlyphs.archive, wide = true) { older = !older }
    }
}

/** What everything is worth, with the months since the record began and what it is made of. */
@Composable
private fun Trend() {
    val books = App.books
    val stands = remember(books, Now.hide) { books.trend }
    var picked: Int? by remember { mutableStateOf(null) }
    var page by rememberSaveable { mutableStateOf("trend") }
    val last = stands.lastIndex
    val at = min(picked ?: last, last)
    val here = stands[at]
    Hero(if (at == last) t("All together") else t("End of {month}", "month" to here.label), money(here.sum)) {
        HeroLine(if (at == 0) t("The record starts here") else sinceThen(stands[0], here))
        if (at == last) Doubts(books.active)
    }
    val label = t("Month")
    val pages = listOfNotNull(
        if (last == 0) null else SwipePage("trend", t("Trend")) {
            Curve(stands.map { Point(it.sum, it.label, it.say) }, at, label, Modifier.padding(GlimMetrics.space4)) { picked = it.takeIf { i -> i != last } }
        },
        if (books.worthByKind.isEmpty() && books.overdrawnKinds.isEmpty()) null else SwipePage("split", t("Split|net worth")) { Donut(Modifier.padding(GlimMetrics.space4)) },
    )
    if (pages.isNotEmpty()) Swipes(pages, page) { page = it }
}
