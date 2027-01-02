package cashcalibur.halleluja.design.ui.settings

import android.os.SystemClock
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Colours
import cashcalibur.halleluja.design.data.Density
import cashcalibur.halleluja.design.data.Look
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.Theme
import cashcalibur.halleluja.design.logic.Flips
import cashcalibur.halleluja.design.logic.Taps
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.Disc
import cashcalibur.halleluja.design.ui.DiscRow
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.IconBtn
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.OwnDisc
import cashcalibur.halleluja.design.ui.Pick
import cashcalibur.halleluja.design.ui.PickerDisc
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Seg
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.colourOf
import cashcalibur.halleluja.design.ui.copy
import cashcalibur.halleluja.design.ui.nameOfColour
import cashcalibur.halleluja.design.ui.rememberMark
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimFieldRow
import io.github.junkerderprovinz.glimstone.GlimGlyphStyle
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimLabelMode
import io.github.junkerderprovinz.glimstone.GlimLayout
import io.github.junkerderprovinz.glimstone.GlimLight
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimMotion
import io.github.junkerderprovinz.glimstone.GlimShape
import io.github.junkerderprovinz.glimstone.GlimSignInSceneChoice
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimToneStrength
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import kotlinx.serialization.json.jsonObject

/** What somebody has found by tapping. It stays on offer as long as the page is open. */
private class Found(look: Look) {
    val stone = Taps(GlimLight.Glow)
    val storm = Taps(GlimMotion.Wild)
    val flips = Flips()
    var hasStone by mutableStateOf(look.light == GlimLight.Stone)
    var hasStorm by mutableStateOf(look.motion == GlimMotion.Storm)
    var hasDisco by mutableStateOf(look.disco)
}

@Composable
internal fun Looks() {
    val phone = App.phone
    val look = phone.look
    val found = remember { Found(phone.look) }
    val set = { next: Look -> phone.look = next }
    Card(t("Appearance"), place = 3) {
        Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) {
            Group(t("Brightness"), listOf(Pick(Theme.System, t("System"), GlimGlyphs.themeSystem), Pick(Theme.Light, t("Light"), GlimGlyphs.sun), Pick(Theme.Dark, t("Dark"), GlimGlyphs.moon)), look.theme) { set(look.copy(theme = it)) }
            Rows {
                SwitchRow("OLED", look.oled, hint = t("Makes the background of the dark design completely black.")) { set(look.copy(oled = it)) }
                val session = App.session
                SwitchRow(t("Hide amounts"), session.hide, hint = t("On a phone you can also shake the device to do this.")) { session.hide = it }
            }
            Tone(look, set)
            CardColours(look, found, set)
            Shapes(look, found, set)
            GlimFieldRow(GlimTheme.words.signInScene.label, Modifier.padding(top = GlimMetrics.space4)) { GlimSignInSceneChoice(look.scene, { set(look.copy(scene = it)) }, rememberMark()) }
        }
    }
    Arrangements()
}

@Composable
private fun <T> Group(name: String, items: List<Pick<T>>, value: T, onChange: (T) -> Unit) =
    GlimFieldRow(name) { Seg(name, items, value, Modifier, onChange) }

@Composable
private fun Tone(look: Look, set: (Look) -> Unit) {
    GlimText(t("Base tone"))
    DiscRow(t("Base tone")) {
        Disc(t("Like the accent"), look.tone.isEmpty(), SolidColor(colourOf(look.accent)), { set(look.copy(tone = "")) }) {
            Box(Modifier.fillMaxSize(0.55f).glimSurface(GlimTheme.colors.stoneSurface, glimOutline(GlimTheme.colors.shape.pill)))
        }
        for (hex in ACCENTS) Disc(nameOfColour(hex), look.tone == hex, SolidColor(colourOf(hex)), { set(look.copy(tone = hex)) })
        OwnDisc(look.tone, ACCENTS, Look.GOLD) { set(look.copy(tone = it)) }
    }
    Group(
        t("Strength of the base tone"),
        listOf(Pick(GlimToneStrength.Neutral, t("Neutral"), GlimGlyphs.toneNeutral), Pick(GlimToneStrength.Soft, t("Subtle"), GlimGlyphs.toneSoft), Pick(GlimToneStrength.Strong, t("Strong"), GlimGlyphs.toneStrong)),
        look.strength,
    ) { set(look.copy(strength = it)) }
}

@Composable
private fun CardColours(look: Look, found: Found, set: (Look) -> Unit) {
    Group(
        t("Colours"),
        listOf(Pick(Colours.Off, t("One"), Glyphs.colourOne), Pick(Colours.On, t("Colourful"), Glyphs.colourMany), Pick(Colours.Reactive, t("On touch"), GlimGlyphs.labelReactive)),
        look.colours,
    ) {
        val disco = it == Colours.On && found.flips.turnOn(SystemClock.uptimeMillis())
        if (disco) found.hasDisco = true
        set(look.copy(colours = it, disco = look.disco || disco))
    }
    if (look.colours == Colours.Off) {
        GlimText(t("Accent colour"))
        DiscRow(t("Accent colour")) {
            for (hex in ACCENTS) Disc(nameOfColour(hex), look.accent == hex, SolidColor(colourOf(hex)), { set(look.copy(accent = hex)) })
            OwnDisc(look.accent, ACCENTS, Look.GOLD) { set(look.copy(accent = it)) }
        }
        return
    }
    GlimText(t("Colour palette"))
    Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space2), verticalAlignment = Alignment.CenterVertically) {
        DiscRow(t("Colour palette"), Modifier.weight(1f)) {
            look.palette.forEachIndexed { i, hex ->
                PickerDisc(t("Change colour {n}", "n" to i + 1), null, SolidColor(colourOf(hex)), hex, Look.PALETTE) { set(look.copy(palette = look.palette.toMutableList().apply { this[i] = it })) }
            }
        }
        if (look.palette != Look.PALETTE) IconBtn(t("Reset the colour palette"), GlimGlyphs.undo, size = 18.dp) { set(look.copy(palette = Look.PALETTE)) }
    }
    Rows {
        SwitchRow(t("Colour rotation"), look.rotate, hint = t("Every start begins with a different colour.")) { set(look.copy(rotate = it)) }
        if (found.hasDisco) SwitchRow(t("Disco"), look.disco) { set(look.copy(disco = it)) }
    }
}

@Composable
private fun Shapes(look: Look, found: Found, set: (Look) -> Unit) {
    Group(t("Corners"), listOf(Pick(GlimShape.Round, t("Round"), GlimGlyphs.cornerRound), Pick(GlimShape.Soft, t("Soft"), GlimGlyphs.cornerSoft), Pick(GlimShape.Square, t("Square"), GlimGlyphs.cornerSquare)), look.shape) { set(look.copy(shape = it)) }
    val stone = if (found.hasStone) listOf(Pick(GlimLight.Stone, t("Stone"), GlimGlyphs.lightStone)) else emptyList()
    Group(t("Lighting"), listOf(Pick(GlimLight.Off, t("Off"), GlimGlyphs.lightOff), Pick(GlimLight.Edge, t("Edge"), GlimGlyphs.lightEdge), Pick(GlimLight.Glow, t("Glow"), GlimGlyphs.lightGlow)) + stone, look.light) {
        val new = found.stone.press(it, look.light)
        if (new) found.hasStone = true
        set(look.copy(light = if (new) GlimLight.Stone else it))
    }
    Group(t("Icons"), listOf(Pick(GlimGlyphStyle.Filled, t("Filled"), GlimGlyphs.glyphsFilled), Pick(GlimGlyphStyle.Line, t("Line"), GlimGlyphs.glyphsLine)), look.glyphs) { set(look.copy(glyphs = it)) }
    Group(t("Layout"), listOf(Pick(GlimLayout.Cards, t("With cards"), GlimGlyphs.layoutCards), Pick(GlimLayout.Flat, t("Without cards"), GlimGlyphs.layoutFlat)), look.layout) { set(look.copy(layout = it)) }
    Group(
        t("Row height"),
        listOf(Pick(Density.Compact, t("Tight"), GlimGlyphs.rowCompact), Pick(Density.Normal, t("Normal"), GlimGlyphs.rowMedium), Pick(Density.Airy, t("Airy"), GlimGlyphs.rowComfortable)),
        look.density,
    ) { set(look.copy(density = it)) }
    Group(
        t("Button labels"),
        listOf(Pick(GlimLabelMode.Text, t("Text"), GlimGlyphs.labelText), Pick(GlimLabelMode.TextGlyph, t("Both"), GlimGlyphs.labelTextGlyph), Pick(GlimLabelMode.Glyph, t("Icon"), GlimGlyphs.labelGlyph)),
        look.labels,
    ) { set(look.copy(labels = it)) }
    val storm = if (found.hasStorm) listOf(Pick(GlimMotion.Storm, t("Storm"), GlimGlyphs.motionStorm)) else emptyList()
    Group(t("Animations"), listOf(Pick(GlimMotion.Off, t("Off"), GlimGlyphs.motionOff), Pick(GlimMotion.Subtle, t("Subtle"), GlimGlyphs.motionSubtle), Pick(GlimMotion.Wild, t("Wild"), GlimGlyphs.motionWild)) + storm, look.motion) {
        val new = found.storm.press(it, look.motion)
        if (new) found.hasStorm = true
        set(look.copy(motion = if (new) GlimMotion.Storm else it))
    }
}

/** What was moved or put away on the pages, and how it comes back. */
@Composable
private fun Arrangements() {
    val session = App.session
    val prefs = session.prefs
    fun clear(what: String) = jsonOf(mapOf(what to emptyList<String>())).jsonObject
    Card(t("Arrangement"), place = 4) {
        Rows {
            ListRow(t("Cards on the overview"), tile = { ArtTile("h-spielkarten") }) { session.open(Sheet.Cards) }
            if (prefs.settings.isNotEmpty()) ListRow(t("Reset tile order"), tile = { ArtTile("tausch") }, plain = true) { session.run { session.prefer(clear("settings")) } }
            if (prefs.seen.isNotEmpty()) {
                ListRow(t("Show hidden notices again"), tile = { ArtTile("z-megafon") }, plain = true) {
                    session.run { if (session.prefer(clear("seen"))) session.say(t("The hints from your AI are back on the overview.")) }
                }
            }
        }
    }
}

private val ACCENTS = listOf("#FCC419", "#1D99F3", "#6FDC8C", "#FF8389", "#BE95FF", "#FF832B", "#3DDBD9", "#FF7EB6")
