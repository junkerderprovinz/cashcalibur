package cashcalibur.halleluja.design.ui.bookings

import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.logic.CategoryForm
import cashcalibur.halleluja.design.logic.SubPart
import cashcalibur.halleluja.design.logic.artOf
import cashcalibur.halleluja.design.logic.count
import cashcalibur.halleluja.design.logic.currencySign
import cashcalibur.halleluja.design.logic.filled
import cashcalibur.halleluja.design.logic.hasTwins
import cashcalibur.halleluja.design.logic.moved
import cashcalibur.halleluja.design.logic.taxSaid
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Cap
import cashcalibur.halleluja.design.ui.Disc
import cashcalibur.halleluja.design.ui.DiscRow
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.Float
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.IconBtn
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.PickerDisc
import cashcalibur.halleluja.design.ui.Picture
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.SymbolButton
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.amountOnly
import cashcalibur.halleluja.design.ui.colourOf
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.ui.tintAt
import cashcalibur.halleluja.design.ui.tintOf
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GLIM_CONFIRM_ARMED_MS
import io.github.junkerderprovinz.glimstone.GlimButton
import io.github.junkerderprovinz.glimstone.GlimButtonSize
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimTone
import io.github.junkerderprovinz.glimstone.GlimType
import kotlinx.coroutines.delay
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.int

/** Everything about a category in one form. [kind] is that of one which is there already, and [uses] counts the bookings of a subcategory. */
@Composable
internal fun ColumnScope.CategoryFields(form: CategoryForm, kind: Kind?, taken: Boolean, uses: (String) -> Int, onChange: (CategoryForm) -> Unit, onTax: () -> Unit, onArt: (Int?) -> Unit) {
    val catalog = App.phone.catalog
    val ki = App.books.data.ki
    val fixed = kind == Kind.In || kind == Kind.Move
    SymbolButton(catalog.artOf(form), form.name.trim()) { onArt(null) }
    if (fixed) Figure(form.name, Modifier.fillMaxWidth(), 36.sp, GlimType.strong, tracking = -0.03f, align = TextAlign.Center) else Field(t("Name"), form.name, { onChange(form.copy(name = it)) }, hint = t("Name, such as Car"))
    if (taken) Note(t("That name is already taken."), Modifier.announced(urgent = true), GlimNoticeTone.Warn)
    Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space3)) {
        Cap(t("Subcategories"))
        if (form.subs.isNotEmpty()) Subs(form, uses, onChange, onArt)
        if (form.subs.hasTwins) Note(t("One subcategory is there twice."), Modifier.announced(urgent = true), GlimNoticeTone.Warn)
        Btn(t("Add a subcategory"), GlimGlyphs.add, wide = true) { onChange(form.copy(subs = form.subs + SubPart((form.subs.maxOfOrNull { it.key } ?: 0) + 1, guessed = true))) }
    }
    if (ki.on && ki.sort && !fixed) Field(t("Belongs here"), form.words, { onChange(form.copy(words = it)) }, glyph = Glyphs.ki, hint = t("What belongs here? Such as a garage"))
    if (kind == null) {
        val currency = "currency" to currencySign()
        Field(t("{currency} a month at most", currency), form.limit, { onChange(form.copy(limit = it)) }, hint = t("At most per month, in {currency}", currency), typed = Typed.Amount, clean = ::amountOnly)
    }
    if (kind != Kind.Move) {
        val parts = form.subs.filled
        val tile: @Composable () -> Unit = { ArtTile("b-paragraf") }
        if (parts.isEmpty()) SwitchRow(t("For your tax return"), form.tax, tile = tile) { onChange(form.copy(tax = it)) } else ListRow(t("For your tax return"), sub = taxSaid(form.tax, parts), tile = tile, onClick = onTax)
    }
    Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space3)) {
        Cap(t("Colour"))
        TintChoice(form.hue) { onChange(form.copy(hue = it)) }
    }
}

private val GAP = GlimMetrics.space4

/** The subcategories, which change places by their grip. */
@Composable
private fun Subs(form: CategoryForm, uses: (String) -> Int, onChange: (CategoryForm) -> Unit, onArt: (Int?) -> Unit) {
    val current by rememberUpdatedState(form)
    val change by rememberUpdatedState(onChange)
    var held: Int? by remember { mutableStateOf(null) }
    var pulled by remember { mutableFloatStateOf(0f) }
    var high by remember { mutableIntStateOf(0) }
    val gap = with(LocalDensity.current) { GAP.toPx() }

    fun drag(by: Float) {
        val step = high + gap
        val at = current.subs.indexOfFirst { it.key == held }
        val to = if (pulled + by > step / 2) at + 1 else if (pulled + by < -step / 2) at - 1 else at
        pulled += by
        if (to == at || to !in current.subs.indices) return
        change(current.copy(subs = current.subs.moved(at, to)))
        pulled += (at - to) * step
    }

    fun drop() {
        held = null
        pulled = 0f
    }
    Column(verticalArrangement = Arrangement.spacedBy(GAP)) {
        form.subs.forEachIndexed { i, s ->
            key(s.key) {
                val name = s.name.ifEmpty { t("Subcategory") }
                val grip = Modifier
                    .pointerInput(s.key) {
                        detectVerticalDragGestures({ held = s.key }, ::drop, ::drop) { touch, by ->
                            touch.consume()
                            drag(by)
                        }
                    }
                    .semantics {
                        contentDescription = if (s.name.isEmpty()) t("Move the subcategory") else t("Move {name}", "name" to s.name)
                        stateDescription = t("{name}, place {place} of {n}", "name" to name, "place" to i + 1, "n" to form.subs.size)
                        customActions = listOf(i - 1 to t("Move up"), i + 1 to t("Move down")).filter { (to) -> to in form.subs.indices }.map { (to, label) ->
                            CustomAccessibilityAction(label) {
                                onChange(form.copy(subs = form.subs.moved(i, to)))
                                true
                            }
                        }
                    }
                SubRow(
                    s, tintOf(form.hue), s.was?.let(uses) ?: 0,
                    Modifier.zIndex(if (s.key == held) 1f else 0f).graphicsLayer { translationY = if (s.key == held) pulled else 0f }.onSizeChanged { high = it.height },
                    grip, { onArt(s.key) }, { text -> onChange(form.changed(s.key) { it.copy(name = text) }) },
                ) { onChange(form.copy(subs = form.subs - s)) }
            }
        }
    }
}

@Composable
private fun SubRow(s: SubPart, tint: Color, uses: Int, modifier: Modifier, grip: Modifier, onArt: () -> Unit, onName: (String) -> Unit, onDrop: () -> Unit) = Row(modifier, Arrangement.spacedBy(GlimMetrics.space4), Alignment.CenterVertically) {
    val art = App.phone.catalog.artOf(s)
    Box(Modifier.size(24.dp, 48.dp).then(grip), contentAlignment = Alignment.Center) { GlimGlyph(GlimGlyphs.grip, size = 16.dp, color = GlimTheme.colors.stoneTextMuted) }
    val change = if (s.name.isEmpty()) t("Change the picture for the subcategory") else t("Change the picture for {name}", "name" to s.name)
    Box(Modifier.tap(name = change, onClick = onArt)) { Picture(art, Modifier.size(48.dp), s.name, tint) }
    var sure by remember { mutableStateOf(false) }
    Field(t("Subcategory"), s.name, onName, Modifier.weight(1f), hint = t("Name"), sub = if (uses > 0 && !sure) count(uses) else null, named = false, focus = s.was == null)
    val delete = if (s.name.isEmpty()) t("Delete the subcategory") else t("Delete {name}", "name" to s.name)
    if (sure) {
        LaunchedEffect(Unit) {
            delay(GLIM_CONFIRM_ARMED_MS)
            sure = false
        }
        GlimButton(t("Really delete?"), onDrop, tone = GlimTone.Danger, size = GlimButtonSize.Key)
    } else {
        IconBtn(delete, GlimGlyphs.trash, size = 18.dp, boxed = true) { if (uses > 0) sure = true else onDrop() }
    }
}

private fun tintNames() = listOf(t("Red"), t("Orange"), t("Yellow"), t("Green"), t("Turquoise"), t("Blue"), t("Purple"), t("Pink"))

/** The colours of the palette and one of the person's own. */
@Composable
private fun TintChoice(value: JsonPrimitive, onPick: (JsonPrimitive) -> Unit) {
    val look = App.look
    val own = value.content.takeIf { value.isString }
    DiscRow(t("Colour")) {
        tintNames().forEachIndexed { i, name -> Disc(name, value == JsonPrimitive(i), SolidColor(tintAt(i, look)), { onPick(JsonPrimitive(i)) }) }
        val fill = if (own == null) Brush.sweepGradient((look.palette + look.palette[0]).map(::colourOf)) else SolidColor(colourOf(own))
        PickerDisc(if (own == null) t("Your own colour") else t("Your own colour {colour}", "colour" to own), own != null, fill, own ?: look.palette[value.int]) { onPick(JsonPrimitive(it)) }
    }
}
