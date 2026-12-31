package cashcalibur.halleluja.design.ui

import android.os.SystemClock
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Colours
import cashcalibur.halleluja.design.data.Look
import cashcalibur.halleluja.design.data.Theme
import cashcalibur.halleluja.design.data.isHex
import cashcalibur.halleluja.design.data.rgb
import cashcalibur.halleluja.design.words.Words
import io.github.junkerderprovinz.glimstone.GlimButton
import io.github.junkerderprovinz.glimstone.GlimButtonSize
import io.github.junkerderprovinz.glimstone.GlimColors
import io.github.junkerderprovinz.glimstone.GlimConfirmButton
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimLabelMode
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimMotion
import io.github.junkerderprovinz.glimstone.GlimStoneTheme
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimTone
import io.github.junkerderprovinz.glimstone.GlimWords
import io.github.junkerderprovinz.glimstone.LocalGlimColors
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.hover
import io.github.junkerderprovinz.glimstone.withAccent
import kotlin.math.floor
import kotlin.random.Random
import kotlinx.coroutines.delay
import kotlinx.serialization.json.JsonPrimitive

private class Hues(val seed: Int) {
    var shift by mutableFloatStateOf(0f)
}

private val LocalHues = compositionLocalOf { Hues(0) }

private const val HUE_MS = 2400f
private const val HUE_FRAME_MS = 80L

fun colourOf(hex: String): Color = Color(hex.rgb() or (0xFF shl 24))

@Composable
fun Look.isDark(): Boolean = when (theme) {
    Theme.Light -> false
    Theme.Dark -> true
    Theme.System -> isSystemInDarkTheme()
}

/** GlimStone in the [look] of this phone, with the colours of its cards ready for [Hued]. */
@Composable
fun LookTheme(look: Look, content: @Composable () -> Unit) {
    val turned = remember { Random.nextInt(Look.PALETTE.size) }
    val hues = remember(look.rotate) { Hues(if (look.rotate) turned else 0) }
    if (look.colours != Colours.Off && look.disco) {
        LaunchedEffect(hues, look.motion) {
            val start = withFrameMillis { it }
            while (true) {
                val at = (withFrameMillis { it } - start) / HUE_MS
                hues.shift = if (look.motion == GlimMotion.Off) floor(at) else at
                delay(HUE_FRAME_MS)
            }
        }
    }
    GlimStoneTheme(
        dark = look.isDark(),
        shape = look.shape,
        oled = look.oled,
        accent = colourOf(look.accent),
        tone = look.tone.takeIf(::isHex)?.let(::colourOf),
        toneStrength = look.strength,
        light = look.light,
        glyphs = look.glyphs,
        layout = look.layout,
        motion = look.motion,
        words = remember(Words.language) { GlimWords.of(Words.language.code) },
    ) { CompositionLocalProvider(LocalHues provides hues, content = content) }
}

// Only the accent moves. A picked accent would tint the stone too, and every card would stand on a ground of its own.
private fun GlimColors.hued(hue: Color): GlimColors = withAccent(hue).let {
    copy(accent = it.accent, accentContrast = it.accentContrast, accentSoft = it.accentSoft)
}

private fun GlimColors.resting(): GlimColors = copy(accent = stoneTextSub, accentContrast = stoneSurface, accentSoft = stoneSurface2)

/**
 * Gives [content] the colour at [index] as its accent where the look colours the cards. In the reactive mode it
 * shows only while [active] or under a finger.
 */
@Composable
fun Hued(index: Int, modifier: Modifier = Modifier, active: Boolean = false, content: @Composable () -> Unit) {
    val look = App.look
    if (look.colours == Colours.Off) {
        Box(modifier, propagateMinConstraints = true) { content() }
        return
    }
    val hues = LocalHues.current
    val reactive = look.colours == Colours.Reactive
    var pressed by remember { mutableStateOf(false) }
    val press = if (!reactive) Modifier else Modifier.pointerInput(Unit) {
        awaitEachGesture {
            awaitFirstDown(requireUnconsumed = false)
            pressed = true
            waitForUpOrCancellation()
            pressed = false
        }
    }
    val base = GlimTheme.colors
    val hue = Color(look.hue(index, hues.seed + hues.shift) or (0xFF shl 24))
    CompositionLocalProvider(LocalGlimColors provides if (reactive && !active && !pressed) base.resting() else base.hued(hue)) {
        Box(modifier.then(press), propagateMinConstraints = true) { content() }
    }
}

/** The colour a category has, which it keeps in every look: a place in the palette or a colour of its own. */
@Composable
fun tintOf(hue: JsonPrimitive): Color {
    val look = App.look
    return if (hue.isString && isHex(hue.content)) colourOf(hue.content) else tintAt(hue.content.toIntOrNull() ?: 0, look)
}

fun tintAt(index: Int, look: Look): Color = Color(look.hue(index) or (0xFF shl 24))

/** Draws [content] with [tint] as its accent, or as it is without one. */
@Composable
fun Tinted(tint: Color?, content: @Composable () -> Unit) {
    val base = GlimTheme.colors
    if (tint == null) content() else CompositionLocalProvider(LocalGlimColors provides remember(base, tint) { base.hued(tint) }, content = content)
}

/** How the app itself moves at each level, beside what GlimStone brings. Times are in milliseconds. */
class Pace(val page: Dp, val pageMs: Int, val arrive: Dp, val arriveMs: Int, val arriveStep: Int, val draw: Int, val roll: Int, val rollStep: Int, val pop: Int, val popStep: Int, val popFrom: Float, val coin: Int, val float: Dp, val sway: Float, val bob: Dp)

private val SUBTLE = Pace(10.dp, 200, 10.dp, 260, 30, 420, 360, 15, 240, 50, 0.8f, 900, 0.dp, 0f, 3.dp)
private val WILD = Pace(46.dp, 460, 34.dp, 620, 80, 1100, 1000, 70, 620, 130, 0.2f, 1900, 6.dp, 1.6f, 7.dp)
private val OFF = Pace(0.dp, 0, 0.dp, 0, 0, 0, 0, 0, 0, 0, 1f, 0, 0.dp, 0f, 0.dp)
private val STORM = Pace(90.dp, 620, 70.dp, 800, 110, 1500, 1400, 110, 800, 170, 0f, 2600, 11.dp, 4f, 12.dp)

val GlimMotion.pace: Pace
    get() = when (this) {
        GlimMotion.Off -> OFF
        GlimMotion.Subtle -> SUBTLE
        GlimMotion.Wild -> WILD
        GlimMotion.Storm -> STORM
    }

/** A movement that takes [ms] and does not run at all where the look is still. */
fun <T> paced(ms: Int, easing: Easing, delay: Int = 0) = tween<T>(ms, if (ms == 0) 0 else delay, easing)

/** When the page in view appeared. What is scrolled into view later stands still. */
val LocalBorn = staticCompositionLocalOf { 0L }

private const val ARRIVING_MS = 300L

/** Lets a part of a new page rise into its [place] after the ones above it. */
@Composable
fun Modifier.arrive(place: Int): Modifier {
    val motion = GlimTheme.motion
    val pace = motion.pace
    val born = LocalBorn.current
    val at = remember { Animatable(if (pace.arriveMs == 0 || SystemClock.uptimeMillis() - born > ARRIVING_MS) 1f else 0f) }
    LaunchedEffect(Unit) { at.animateTo(1f, paced(pace.arriveMs, motion.spring, place * pace.arriveStep)) }
    return graphicsLayer {
        alpha = (at.value * 2).coerceIn(0f, 1f)
        translationY = (1 - at.value) * pace.arrive.toPx()
    }
}

/** Takes a tap without a ripple, which GlimStone does not have. */
@Composable
fun Modifier.tap(enabled: Boolean = true, role: Role = Role.Button, name: String? = null, onClick: () -> Unit): Modifier {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val scale = GlimTheme.motion.pressScale
    return graphicsLayer { if (pressed) { scaleX = scale; scaleY = scale } }
        .clickable(source, indication = null, enabled = enabled, role = role, onClick = onClick)
        .then(if (name == null) Modifier else Modifier.semantics { contentDescription = name })
}

/**
 * A button in the label mode of the look. With [main] it is the one a page or a window is there for, and [wide] takes
 * the whole width. One with an [ask] puts that question first and wants a second tap.
 */
@Composable
fun Btn(
    label: String,
    glyph: GlimGlyphData,
    modifier: Modifier = Modifier,
    main: Boolean = false,
    wide: Boolean = false,
    ask: String? = null,
    enabled: Boolean = true,
    busy: Boolean = false,
    onClick: () -> Unit,
) {
    val room = if (wide) modifier.fillMaxWidth() else modifier
    val mode = App.look.labels
    if (ask != null) {
        GlimConfirmButton(label, onClick, room.heightIn(min = GlimMetrics.btnHKey), glyph, question = ask, mode = mode, enabled = enabled, busy = busy)
    } else {
        GlimButton(label, onClick.takeIf { enabled }, room, glyph, if (main) GlimTone.Accent else GlimTone.Neutral, mode, busy, size = GlimButtonSize.Key)
    }
}

/** A button in the row of a connection or a way to sign in, where only the glyph has room. */
@Composable
fun GlyphBtn(label: String, glyph: GlimGlyphData, enabled: Boolean = true, onClick: () -> Unit) = GlimButton(label, onClick.takeIf { enabled }, glyph = glyph, mode = GlimLabelMode.Glyph)

/** A button that is its glyph alone and reads its [label] out. A [boxed] one stands beside a field. */
@Composable
fun IconBtn(label: String, glyph: GlimGlyphData, modifier: Modifier = Modifier, size: Dp = 20.dp, enabled: Boolean = true, boxed: Boolean = false, onClick: () -> Unit) {
    val c = GlimTheme.colors
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    Box(
        modifier
            .size(48.dp)
            .glimSurface(if (pressed) c.hover else if (boxed) c.stoneSurface2 else Color.Transparent, glimOutline(c.shape.control))
            .clickable(source, indication = null, enabled = enabled, role = Role.Button, onClick = onClick)
            .semantics { contentDescription = label }
            .alpha(if (enabled) 1f else 0.38f),
        contentAlignment = Alignment.Center,
    ) { GlimGlyph(glyph, size = size, color = c.stoneTextSub) }
}

/** Ends the glyph of an [IconBtn] where the row ends, so that only its touch area reaches further. */
fun Modifier.flushEnd(size: Dp): Modifier = layout { measurable, constraints ->
    val placeable = measurable.measure(constraints)
    layout(placeable.width - ((48.dp - size) / 2).roundToPx(), placeable.height) { placeable.placeRelative(0, 0) }
}
