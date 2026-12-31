package cashcalibur.halleluja.design.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.BiasAbsoluteAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Look
import cashcalibur.halleluja.design.data.isHex
import cashcalibur.halleluja.design.logic.Hsv
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.glimOutline
import kotlin.math.min

private val DISC = 32.dp
private val TOUCH = 44.dp
private const val HUE_MAX = 359f
private val WHEEL = listOf(Color.Red, Color.Yellow, Color.Green, Color.Cyan, Color.Blue, Color.Magenta, Color.Red)

/** What a colour of the palette is called, or its number where it has no name. */
fun nameOfColour(hex: String): String = when (Look.PALETTE.indexOf(hex.uppercase())) {
    0 -> t("Red")
    1 -> t("Orange")
    2 -> t("Sunflower")
    3 -> t("Green")
    4 -> t("Teal")
    5 -> t("Blue")
    6 -> t("Purple")
    7 -> t("Magenta")
    else -> hex.uppercase()
}

/** Colours side by side, as large as the row has room for. */
@Composable
fun DiscRow(label: String, modifier: Modifier = Modifier, discs: @Composable () -> Unit) = Layout(discs, modifier.fillMaxWidth().selectableGroup().semantics { contentDescription = label }) { all, constraints ->
    val gap = GlimMetrics.space2.roundToPx()
    val wide = min(DISC.roundToPx() + GlimMetrics.space2.roundToPx(), (constraints.maxWidth - gap * (all.size - 1)) / all.size)
    val placed = all.map { it.measure(Constraints.fixed(wide, TOUCH.roundToPx())) }
    layout(constraints.maxWidth, TOUCH.roundToPx()) { placed.forEachIndexed { i, disc -> disc.placeRelative(i * (wide + gap), 0) } }
}

/** One colour of a [DiscRow]. One that is not [on] or off, but only opens something, is a button. */
@Composable
fun Disc(name: String, on: Boolean?, fill: Brush, onClick: () -> Unit, content: @Composable () -> Unit = {}) {
    val c = GlimTheme.colors
    val pill = glimOutline(c.shape.pill)
    Box(
        Modifier.tap(role = if (on == null) Role.Button else Role.RadioButton, name = name, onClick = onClick).then(if (on == null) Modifier else Modifier.semantics { selected = on }),
        contentAlignment = Alignment.Center,
    ) {
        Box(Modifier.widthIn(max = DISC).aspectRatio(1f).border(2.dp, if (on == true) c.stoneText else c.stoneBorder, pill).padding(4.dp).clip(pill).background(fill), contentAlignment = Alignment.Center) { content() }
    }
}

/** A disc that opens the picker for [hex] and hands on every colour somebody passes through. */
@Composable
fun PickerDisc(name: String, on: Boolean?, fill: Brush, hex: String, swatches: List<String> = emptyList(), onPick: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Disc(name, on, fill, { open = true }) { if (open) Float({ open = false }) { ColourPicker(hex, swatches, onPick) } }
}

/** A colour that is in no [presets], or the whole palette while there is none. */
@Composable
fun OwnDisc(hex: String, presets: List<String>, start: String, onPick: (String) -> Unit) {
    val own = hex.takeIf { it.isNotEmpty() && it.uppercase() !in presets }
    val fill = if (own == null) Brush.sweepGradient((Look.PALETTE + Look.PALETTE[0]).map(::colourOf)) else SolidColor(colourOf(own))
    PickerDisc(if (own == null) t("Own colour") else t("Own colour {hex}", "hex" to own), own != null, fill, hex.ifEmpty { start }, onPick = onPick)
}

/** A field of saturation and brightness over a band of hues, with the number of the colour under them. */
@Composable
private fun ColourPicker(start: String, swatches: List<String>, onPick: (String) -> Unit) {
    var colour by remember { mutableStateOf(Hsv.of(start)) }
    var number by remember { mutableStateOf(start) }
    fun move(to: Hsv) {
        colour = to
        number = to.hex
        onPick(to.hex)
    }
    Column(Modifier.width(244.dp).padding(GlimMetrics.space6), Arrangement.spacedBy(GlimMetrics.space4)) {
        Shade(colour, ::move)
        Hues(colour, ::move)
        Field(t("Hex"), number, {
            number = it
            val typed = "#" + it.removePrefix("#")
            if (isHex(typed)) {
                colour = Hsv.of(typed)
                onPick(typed.uppercase())
            }
        }, typed = Typed.Code, clean = { it.trim().take(HEX_LENGTH) }, onDone = {})
        if (swatches.isNotEmpty()) DiscRow(t("Colour palette")) { for (hex in swatches) Disc(nameOfColour(hex), hex == colour.hex, SolidColor(colourOf(hex)), { move(Hsv.of(hex)) }) }
    }
}

private const val HEX_LENGTH = 7

@Composable
private fun Shade(colour: Hsv, onMove: (Hsv) -> Unit) {
    val name = t("Saturation and brightness")
    val now by rememberUpdatedState(colour)
    Box(
        Modifier
            .fillMaxWidth()
            .height(112.dp)
            .clip(glimOutline(GlimTheme.colors.shape.control))
            .background(Color.hsv(colour.hue, 1f, 1f))
            .background(Brush.horizontalGradient(listOf(Color.White, Color.Transparent)))
            .background(Brush.verticalGradient(listOf(Color.Transparent, Color.Black)))
            .dragged { onMove(now.copy(saturation = it.x, value = 1 - it.y)) }
            .semantics { contentDescription = name },
    ) { Box(Modifier.align(across(colour.saturation, 1 - colour.value)).size(12.dp).shadow(2.dp, CircleShape).border(2.dp, Color.White, CircleShape)) }
}

@Composable
private fun Hues(colour: Hsv, onMove: (Hsv) -> Unit) {
    val name = t("Hue")
    val now by rememberUpdatedState(colour)
    val mark = RoundedCornerShape(3.dp)
    Box(
        Modifier
            .fillMaxWidth()
            .height(TOUCH)
            .dragged { onMove(now.copy(hue = it.x * HUE_MAX)) }
            .semantics {
                contentDescription = name
                progressBarRangeInfo = ProgressBarRangeInfo(colour.hue, 0f..HUE_MAX)
                setProgress {
                    onMove(now.copy(hue = it.coerceIn(0f, HUE_MAX)))
                    true
                }
            },
    ) {
        Box(Modifier.align(Alignment.Center).fillMaxWidth().height(14.dp).clip(glimOutline(GlimTheme.colors.shape.pill)).background(Brush.horizontalGradient(WHEEL)))
        Box(Modifier.align(across(colour.hue / HUE_MAX, 0.5f)).size(8.dp, 18.dp).shadow(2.dp, mark).background(Color.White, mark))
    }
}

// Both run from left to right in every language, so their marks do too.
private fun across(x: Float, y: Float): Alignment = BiasAbsoluteAlignment(x * 2 - 1, y * 2 - 1)

/** Hands [onMove] where the finger is, as shares of the width and the height. */
@Composable
private fun Modifier.dragged(onMove: (Offset) -> Unit): Modifier {
    val report by rememberUpdatedState(onMove)
    return pointerInput(Unit) {
        fun at(p: Offset) = report(Offset((p.x / size.width).coerceIn(0f, 1f), (p.y / size.height).coerceIn(0f, 1f)))
        awaitEachGesture {
            val down = awaitFirstDown()
            at(down.position)
            drag(down.id) {
                at(it.position)
                it.consume()
            }
        }
    }
}
