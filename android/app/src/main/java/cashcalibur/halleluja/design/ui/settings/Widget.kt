package cashcalibur.halleluja.design.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.HomeWidget
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.WidgetPrefs
import cashcalibur.halleluja.design.logic.glance
import cashcalibur.halleluja.design.logic.heldBy
import cashcalibur.halleluja.design.logic.span
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.ui.AccountTile
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Cap
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.Chip
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.PickGrid
import cashcalibur.halleluja.design.ui.RangeWheels
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.copy
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonObject

@Composable
internal fun WidgetPage() {
    Preview()
    Card(t("Shows"), place = 0) { Shows() }
    Card(t("Spending and income"), place = 1) { SpanPick() }
    Card(t("Home screen"), place = 2) {
        Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space6)) {
            Discreet()
            val context = LocalContext.current
            if (HomeWidget.canPin(context)) Btn(t("Put it on the home screen"), GlimGlyphs.add, wide = true) { HomeWidget.pin(context) }
        }
    }
}

/** The same choices for somebody who holds the widget on the home screen. */
@Composable
fun WidgetWindow() = SheetFrame(t("Widget")) {
    Preview()
    Shows()
    Cap(t("Spending and income"))
    SpanPick()
    Discreet()
}

/** Changes the widget as it is once the changes before have shown. */
private fun Session.show(change: (WidgetPrefs) -> WidgetPrefs) {
    run { prefer(jsonOf(mapOf("widget" to WIRE.encodeToJsonElement(change(prefs.widget)))).jsonObject) }
}

/** The widget as it will sit on the home screen. */
@Composable
private fun Preview() {
    val c = GlimTheme.colors
    val glance = App.books.glance(App.session.prefs.widget)
    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
        Box(Modifier.widthIn(max = 416.dp).fillMaxWidth().glimSurface(c.stoneSurface, glimOutline(24f), GlimTheme.lighting.raised).padding(horizontal = 20.dp, vertical = 16.dp)) {
            Column(Modifier.semantics(mergeDescendants = true) {}, Arrangement.spacedBy(GlimMetrics.space2)) {
                GlimText(glance.label, Modifier.padding(end = 60.dp), GlimTextStep.Subline, color = c.stoneTextSub)
                Figure(glance.value, size = 30.sp, weight = GlimType.strong, tracking = -0.02f)
                Row(Modifier.padding(top = GlimMetrics.space4), Arrangement.spacedBy(GlimMetrics.space8)) {
                    Part(glance.spentLabel, glance.spent, Modifier.weight(1f))
                    Part(glance.earnedLabel, glance.earned, Modifier.weight(1f))
                }
            }
            Box(Modifier.align(Alignment.TopEnd).size(52.dp).glimSurface(c.accent, glimOutline(c.shape.control), GlimTheme.lighting.accent), contentAlignment = Alignment.Center) { GlimGlyph(GlimGlyphs.add, size = 22.dp, color = c.accentContrast) }
        }
    }
}

@Composable
private fun Part(name: String, value: String, modifier: Modifier) = Column(modifier) {
    GlimText(name, step = GlimTextStep.Subline, color = GlimTheme.colors.stoneTextSub)
    Figure(value, weight = GlimType.strong)
}

@Composable
private fun Shows() {
    val session = App.session
    val books = App.books
    val now = session.prefs.widget.shows
    @Composable
    fun Row(id: String, name: String, sub: String? = null, tile: @Composable () -> Unit) = ListRow(name, sub = sub, tile = tile, picked = id == now, plain = true) { session.show { it.copy(shows = id) } }
    Rows {
        Row("free", t("What is left to spend")) { ArtTile("geldbeutel") }
        for (a in books.active) Row(a.id, named(a.name), books.heldBy(a)) { AccountTile(a) }
        Row("all", t("Everything together")) { ArtTile("tresor") }
    }
}

/** The span the widget adds up spending and income for. */
@Composable
private fun SpanPick() {
    val session = App.session
    val widget = session.prefs.widget
    Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space6)) {
        val label = t("Period")
        PickGrid(Modifier.semantics { contentDescription = label }, columns = 2) {
            for ((id, name) in listOf("week" to t("This week"), "month" to t("This month"), "year" to t("This year"), "own" to t("Your own period"))) {
                Chip(name, id == widget.period.kind) { session.show { it.copy(period = it.span.copy(kind = id)) } }
            }
        }
        if (widget.period.kind == "own") RangeWheels(widget.span.from, widget.span.to) { from, to -> session.show { it.copy(period = it.span.copy(from = from, to = to)) } }
    }
}

@Composable
private fun Discreet() {
    val session = App.session
    SwitchRow(t("Hide amounts"), session.prefs.widget.hide, tile = { ArtTile("h-theatermaske") }) { hide -> session.show { it.copy(hide = hide) } }
}
