package cashcalibur.halleluja.design.ui.overview

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.toggleable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Prefs
import cashcalibur.halleluja.design.logic.cardChoice
import cashcalibur.halleluja.design.logic.isArranged
import cashcalibur.halleluja.design.logic.movedCard
import cashcalibur.halleluja.design.logic.turned
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimSwitch
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface

private fun nameOf(card: String) = when (card) {
    "vermoegen" -> t("My net worth")
    "ki" -> t("Your AI")
    "grenzen" -> t("Spending limits")
    "offen" -> t("Waiting for you")
    "kommt" -> t("Coming up until payday")
    "ziele" -> t("Savings goals")
    "kredite" -> t("Loans")
    "jahr" -> t("Your year")
    "monat" -> t("This month")
    "wofuer" -> t("Monthly spending")
    "zuletzt" -> t("Latest transactions")
    "kasse" -> t("Shared pot")
    "fristen" -> t("Cancellation deadlines")
    "projekte" -> t("Collections")
    else -> t("Dividends")
}

private fun glyphOf(card: String): GlimGlyphData = when (card) {
    "vermoegen" -> Glyphs.wallet
    "ki" -> Glyphs.ki
    "grenzen", "wofuer" -> Glyphs.pie
    "offen" -> GlimGlyphs.notifications
    "kommt" -> GlimGlyphs.calendar
    "ziele" -> GlimGlyphs.star
    "kredite" -> GlimGlyphs.hourglass
    "jahr" -> GlimGlyphs.whatsNew
    "monat" -> Glyphs.trend
    "zuletzt" -> GlimGlyphs.viewList
    "kasse" -> GlimGlyphs.accounts
    "fristen" -> GlimGlyphs.clock
    "projekte" -> GlimGlyphs.folder
    else -> Glyphs.coins
}

private val GAP = 6.dp

/** Order and choice of the overview's cards in one place, for those who would never think of holding one. */
@Composable
fun CardsWindow() {
    val session = App.session
    val prefs = session.prefs
    val cards = App.books.cardChoice(prefs)
    fun move(from: Int, to: Int) = session.arrange(movedCard(session.prefs.cards, cards, from, to))
    val order = rememberReorder(cards, GAP, ::move)
    SheetFrame(t("Customise cards"), steady = true, foot = {
        if (prefs.isArranged) Btn(t("Reset|the cards"), GlimGlyphs.undo) { session.arrange(Prefs.CARDS, Prefs.MORE_CARDS) }
        Btn(t("Done"), GlimGlyphs.check, main = true) { session.close() }
    }) {
        Said("${t("Hold a card and drag it into place.")} ${t("You can also do that right on the overview.")} ${t("There are more cards further down.")}")
        Column(Modifier.padding(top = 4.dp), Arrangement.spacedBy(GAP)) {
            cards.forEachIndexed { i, card ->
                key(card) {
                    Movable(order, i) {
                        CardRow(card, card !in prefs.hidden, i, cards.size, ::move) { session.arrange(hidden = session.prefs.hidden.turned(card)) }
                    }
                }
            }
        }
    }
}

@Composable
private fun CardRow(card: String, on: Boolean, i: Int, count: Int, onMove: (from: Int, to: Int) -> Unit, onTurn: () -> Unit) {
    val c = GlimTheme.colors
    val name = nameOf(card)
    val ink = if (on) c.stoneText else c.stoneTextMuted
    // Whoever cannot drag moves the card by one place, and hears where that would be.
    val moves = listOf(i - 1, i + 1).filter { it in 0..<count }.map { to ->
        CustomAccessibilityAction(t("{name}, position {at} of {count}", "name" to name, "at" to to + 1, "count" to count)) {
            onMove(i, to)
            true
        }
    }
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 56.dp)
            .toggleable(on, remember { MutableInteractionSource() }, indication = null, role = Role.Switch) { onTurn() }
            .semantics { customActions = moves }
            .glimSurface(c.stoneSurface2, glimOutline(c.shape.control))
            .padding(horizontal = 14.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        GlimGlyph(GlimGlyphs.grip, size = 16.dp, color = c.stoneTextMuted)
        GlimGlyph(glyphOf(card), size = 20.dp, color = if (on) c.stoneTextSub else c.stoneTextMuted)
        GlimText(name, Modifier.weight(1f), weight = GlimType.medium, color = ink)
        GlimSwitch(name, on, { onTurn() }, Modifier.clearAndSetSemantics {}, hideLabel = true)
    }
}
