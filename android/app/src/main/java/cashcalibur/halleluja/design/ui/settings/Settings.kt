package cashcalibur.halleluja.design.ui.settings

import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.zIndex
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.logic.inOrder
import cashcalibur.halleluja.design.logic.moved
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.Tiles
import cashcalibur.halleluja.design.ui.bookings.Categories
import cashcalibur.halleluja.design.ui.bookings.Rules
import cashcalibur.halleluja.design.ui.people.People
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimSettingsPage
import io.github.junkerderprovinz.glimstone.GlimSettingsTiles
import kotlinx.serialization.json.jsonObject

private class Leaf(val id: String, val glyph: GlimGlyphData, val name: () -> String, val page: @Composable () -> Unit)

private val LEAVES = listOf(
    Leaf("allgemein", GlimGlyphs.gear, { t("General") }) { General() },
    Leaf("aussehen", GlimGlyphs.tabLook, { t("Appearance|the page") }) { Looks() },
    Leaf("banken", Glyphs.bank, { t("Banks & crypto") }) { Banks() },
    Leaf("kategorien", Glyphs.pie, { t("Categories") }) { Categories() },
    Leaf("regeln", GlimGlyphs.sort, { t("Rules") }) { Rules() },
    Leaf("ki", Glyphs.ki, { t("AI") }) { Assistant() },
    Leaf("personen", GlimGlyphs.accounts, { t("People") }) { People() },
    Leaf("widget", GlimGlyphs.phone, { t("Widget") }) { WidgetPage() },
    Leaf("sperre", GlimGlyphs.tabSecurity, { t("Lock") }) { Lock() },
    Leaf("daten", GlimGlyphs.database, { t("Data") }) { Moving() },
    Leaf("info", GlimGlyphs.info, { t("About") }) { About() },
)

private fun leaf(id: String) = LEAVES.find { it.id == id }

/** The name of a page of the settings, or null where there is none by this [id]. */
fun settingName(id: String): String? = leaf(id)?.name?.invoke()

fun settingGlyph(id: String): GlimGlyphData? = leaf(id)?.glyph

@Composable
fun SettingsPage(id: String?) = Paged {
    val leaf = id?.let(::leaf)
    if (leaf == null) Overview() else leaf.page()
}

@Composable
private fun Overview() {
    val session = App.session
    Tiles(LEAVES.inOrder(session.prefs.settings) { it.id }, { session.view.go(Page.Settings, it.id) }) { order ->
        session.run { session.prefer(jsonOf(mapOf("settings" to order.map { it.id })).jsonObject) }
    }
    if (App.books.data.locked) SignOut()
}

@Composable
internal fun SignOut(modifier: Modifier = Modifier) {
    val session = App.session
    Btn(t("Sign out"), GlimGlyphs.signOut, modifier, wide = true) { session.run { session.signOut() } }
}

/** The pages as tiles. One that is held moves with the finger to another place. */
@Composable
private fun Tiles(leaves: List<Leaf>, onOpen: (Leaf) -> Unit, onOrder: (List<Leaf>) -> Unit) {
    var order by remember(leaves) { mutableStateOf(leaves) }
    var held: Leaf? by remember { mutableStateOf(null) }
    var pulled by remember { mutableFloatStateOf(0f) }
    var high by remember { mutableIntStateOf(0) }
    val touch = LocalHapticFeedback.current
    val gap = with(LocalDensity.current) { GAP.toPx() }

    fun drag(by: Float) {
        val step = high + gap
        val at = order.indexOf(held)
        val to = if (pulled + by > step / 2) at + 1 else if (pulled + by < -step / 2) at - 1 else at
        pulled += by
        if (to == at || to !in order.indices) return
        order = order.moved(at, to)
        pulled += (at - to) * step
    }
    Column(verticalArrangement = Arrangement.spacedBy(GAP)) {
        order.forEachIndexed { i, leaf ->
            key(leaf.id) {
                Box(
                    Modifier
                        .zIndex(if (leaf == held) 1f else 0f)
                        .graphicsLayer { translationY = if (leaf == held) pulled else 0f }
                        .onSizeChanged { high = it.height }
                        .pointerInput(leaf.id, leaves) {
                            fun drop() {
                                held = null
                                pulled = 0f
                                if (order != leaves) onOrder(order)
                            }
                            detectDragGesturesAfterLongPress(
                                onDragStart = {
                                    held = leaf
                                    touch.performHapticFeedback(HapticFeedbackType.LongPress)
                                },
                                onDragEnd = ::drop,
                                onDragCancel = ::drop,
                            ) { change, by ->
                                change.consume()
                                drag(by.y)
                            }
                        }
                        .semantics {
                            customActions = listOf(i - 1 to t("Move up"), i + 1 to t("Move down")).filter { (to) -> to in order.indices }.map { (to, name) ->
                                CustomAccessibilityAction(name) {
                                    onOrder(order.moved(i, to))
                                    true
                                }
                            }
                        },
                ) { GlimSettingsTiles(emptyList(), GlimSettingsPage(leaf.id, leaf.name(), leaf.glyph), { onOpen(leaf) }) }
            }
        }
    }
}

private val GAP = GlimMetrics.space4
