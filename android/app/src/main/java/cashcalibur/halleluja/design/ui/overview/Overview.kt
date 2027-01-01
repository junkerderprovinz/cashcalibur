package cashcalibur.halleluja.design.ui.overview

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Filter
import cashcalibur.halleluja.design.logic.Listing
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.movedCard
import cashcalibur.halleluja.design.logic.shownCards
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.CARD_GAP
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.Rolling
import cashcalibur.halleluja.design.ui.people.PotCard
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimArt
import io.github.junkerderprovinz.glimstone.GlimArtData
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimType
import kotlinx.serialization.json.JsonObject

@Composable
fun OverviewPage() = Paged {
    val session = App.session
    val prefs = session.prefs
    val shown = App.books.shownCards(prefs)
    val order = rememberReorder(shown, CARD_GAP) { from, to -> session.arrange(movedCard(session.prefs.cards, shown, from, to)) }
    Heads()
    shown.forEachIndexed { i, card -> key(card) { Movable(order, i) { HomeCard(card) } } }
    Btn(t("Customise cards"), GlimGlyphs.sliders, wide = true) { session.open(Sheet.Cards) }
}

/** Keeps the order of the cards, and which of them are off. */
internal fun Session.arrange(cards: List<String>? = null, hidden: List<String>? = null) {
    val patch = listOf("cards" to cards, "hidden" to hidden).mapNotNull { (name, list) -> list?.let { name to jsonOf(it) } }
    run { prefer(JsonObject(patch.toMap())) }
}

@Composable
private fun HomeCard(card: String) = when (card) {
    "vermoegen" -> WorthCard()
    "ki" -> KiCard()
    "grenzen" -> LimitsCard()
    "offen" -> WaitingCard()
    "kommt" -> ComingCard()
    "kasse" -> PotCard()
    "ziele" -> GoalsCard()
    "kredite" -> LoansCard()
    "jahr" -> ReviewCard()
    "monat" -> MonthCard()
    "wofuer" -> SpendingCard()
    "zuletzt" -> LatestCard()
    "fristen" -> DeadlineCard()
    "projekte" -> ProjectsCard()
    else -> DividendsCard()
}

/** The headline of a card, which leads to its page. Below it stands [sub], and then whatever else belongs to it. */
@Composable
internal fun Lead(name: String, cents: Long, sub: List<String>, onClick: () -> Unit, below: @Composable () -> Unit = {}) = Column(
    Modifier.fillMaxWidth().tap(name = (listOf(name, money(cents)) + sub).joinToString(", "), onClick = onClick).clearAndSetSemantics {},
) {
    val c = GlimTheme.colors
    Row(verticalAlignment = Alignment.CenterVertically) {
        Rolling(money(cents), glimType(28.sp, -0.02f, GlimType.strong, c.stoneText), Modifier.weight(1f))
        GlimGlyph(GlimGlyphs.forward, size = 14.dp, color = c.stoneTextMuted)
    }
    for (line in sub) GlimText(line, step = GlimTextStep.Subline, color = c.stoneTextSub)
    below()
}

/** What a card shows that has nothing to say yet, with the way to change that. */
@Composable
internal fun Empty(art: GlimArtData, title: String, action: @Composable () -> Unit = {}) = Column(
    Modifier.fillMaxWidth().padding(vertical = GlimMetrics.space6),
    Arrangement.spacedBy(GlimMetrics.space6),
    Alignment.CenterHorizontally,
) {
    GlimArt(art, Modifier.width(120.dp), small = true)
    GlimText(title, weight = GlimType.medium, color = GlimTheme.colors.stoneTextSub, textAlign = TextAlign.Center)
    action()
}

/** Opens the list with just these bookings. Archived accounts count in every sum a [filter] comes from, so they show as well. */
internal fun Session.showAll(filter: Filter = Filter.NONE) {
    view.listing = Listing(filter, archive = filter.active && books.data.accounts.any { it.archived })
    view.go(Page.Bookings)
}
