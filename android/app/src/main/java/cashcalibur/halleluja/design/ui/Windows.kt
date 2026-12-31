package cashcalibur.halleluja.design.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.layoutId
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.LocalGlimColors
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType
import io.github.junkerderprovinz.glimstone.isLight
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

private const val FLING = 1200f
private const val LET_GO = 0.25f

/** How far the window in view has slid down: 0 while it is open, 1 when it is gone. */
private class Slide(private val scope: CoroutineScope, private val ms: () -> Int, private val held: () -> Boolean, val leave: () -> Unit) {
    val down = Animatable(1f)
    var height by mutableIntStateOf(0)

    fun drag(by: Float) {
        if (height > 0) scope.launch { down.snapTo((down.value + by / height).coerceIn(0f, 1f)) }
    }

    fun drop(speed: Float) {
        if (!held() && (down.value > LET_GO || speed > FLING)) leave() else scope.launch { down.animateTo(0f, tween(ms())) }
    }
}

private val LocalSlide = compositionLocalOf<Slide> { error("no window") }

/**
 * Slides the window for [open] up over the page and down again when it is null. The words in it stay until it is gone.
 * One that is [held] only goes by its own buttons.
 */
@Composable
fun <T : Any> WindowHost(open: T?, onClose: () -> Unit, held: Boolean = false, window: @Composable (T) -> Unit) {
    val motion = GlimTheme.motion
    val scope = rememberCoroutineScope()
    var shown by remember { mutableStateOf(open) }
    val stays by rememberUpdatedState(held)
    val slide = remember { Slide(scope, { motion.controlDur }, { stays }, onClose) }
    LaunchedEffect(open) {
        if (open != null) {
            shown = open
            slide.down.animateTo(0f, tween(motion.modalDur, easing = motion.ease))
        } else if (shown != null) {
            slide.down.animateTo(1f, tween(motion.modalDur, easing = motion.ease))
            shown = null
        }
    }
    val now = shown ?: return
    BackHandler(open != null) { if (!held) onClose() }
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
        Box(
            Modifier.fillMaxSize().alpha(1f - slide.down.value).background(GlimTheme.colors.glimScrim)
                .clickable(remember { MutableInteractionSource() }, indication = null, enabled = open != null && !held, onClick = onClose),
        )
        key(now) { CompositionLocalProvider(LocalSlide provides slide) { Hued(0) { window(now) } } }
    }
}

/** The parts of a window, or of a page that asks the same, for the step it is at. */
class FrameParts(
    val title: String,
    val hint: String? = null,
    val at: String = title,
    val back: (() -> Unit)? = null,
    val foot: (@Composable () -> Unit)? = null,
    val list: (LazyListScope.() -> Unit)? = null,
    val body: @Composable ColumnScope.() -> Unit,
)

private val STEADY = 672.dp

/**
 * A window inside a [WindowHost]. A [steady] one keeps its height through all of its steps, of which [at] names the one
 * in view, and [back] leads to the step before. A [roomy] one takes all the room there is and brings its own buttons.
 * With a [list] the [body] stands still over it. Without a [foot] there is a button that closes the window.
 */
@Composable
fun SheetFrame(
    title: String,
    hint: String? = null,
    back: (() -> Unit)? = null,
    foot: (@Composable () -> Unit)? = null,
    steady: Boolean = false,
    roomy: Boolean = false,
    at: String = title,
    list: (LazyListScope.() -> Unit)? = null,
    body: @Composable ColumnScope.() -> Unit,
) {
    val slide = LocalSlide.current
    val page = GlimTheme.colors
    // On the dark ramps the second surface all but matches a window, so everything on it moves up one step.
    val c = if (page.isLight) page else page.copy(stoneSurface2 = page.stoneSurface3, stoneSurface3 = page.stoneHoverRaised)
    val corner = c.shape.card.dp + 4.dp
    val height: Dp = LocalWindowInfo.current.containerDpSize.height * 0.92f
    if (back != null) BackHandler(onBack = back)
    CompositionLocalProvider(LocalGlimColors provides c) {
        Column(
            Modifier
                .offset { IntOffset(0, (slide.down.value * slide.height).roundToInt()) }
                .fillMaxWidth()
                .onSizeChanged { slide.height = it.height }
                .glimSurface(c.surfaceOverlay, RoundedCornerShape(topStart = corner, topEnd = corner), GlimTheme.lighting.modal)
                .clickable(remember { MutableInteractionSource() }, indication = null) {}
                .semantics { paneTitle = title; isTraversalGroup = true }
                .windowInsetsPadding(WindowInsets.navigationBars.union(WindowInsets.ime))
                .then(if (roomy) Modifier.height(height) else if (steady) Modifier.height(min(height, STEADY)) else Modifier.heightIn(max = height)),
        ) {
            Head(title, hint, back, slide)
            val pull = Modifier.nestedScroll(remember(slide) { PullDown(slide) })
            val room = Modifier.weight(1f, fill = steady || roomy)
            val sides = PaddingValues(start = 20.dp, end = 20.dp, top = 8.dp, bottom = 12.dp)
            key(at) {
                if (roomy) {
                    Column(room.fillMaxWidth(), content = body)
                } else {
                    Column(
                        if (list == null) room.then(pull).verticalScroll(rememberScrollState()).padding(sides) else Modifier.padding(horizontal = 20.dp),
                        verticalArrangement = Arrangement.spacedBy(GlimMetrics.space5),
                        content = body,
                    )
                }
                if (list != null) LazyColumn(room.then(pull).fillMaxWidth(), contentPadding = sides, verticalArrangement = Arrangement.spacedBy(GlimMetrics.space1), content = list)
            }
            if (!roomy) Foot(Modifier.padding(start = 20.dp, end = 20.dp, top = 8.dp, bottom = 20.dp)) { if (foot == null) Shut() else foot() }
        }
    }
}

/** The same for a window that goes through steps. */
@Composable
fun SheetFrame(parts: FrameParts, steady: Boolean = true) = SheetFrame(parts.title, parts.hint, parts.back, parts.foot, steady, at = parts.at, list = parts.list, body = parts.body)

@Composable
private fun Head(title: String, hint: String?, back: (() -> Unit)?, slide: Slide) = Column(
    Modifier.fillMaxWidth().draggable(rememberDraggableState(slide::drag), Orientation.Vertical, onDragStopped = { slide.drop(it) }),
) {
    val c = GlimTheme.colors
    Box(Modifier.align(Alignment.CenterHorizontally).padding(top = 8.dp).size(36.dp, 4.dp).glimSurface(c.stoneTextMuted.copy(alpha = 0.6f), RoundedCornerShape(2.dp)))
    Row(Modifier.fillMaxWidth().heightIn(min = 40.dp).padding(start = if (back == null) 20.dp else 6.dp, end = 20.dp, top = 6.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        if (back != null) IconBtn(t("Back"), GlimGlyphs.back, size = 18.dp, onClick = back)
        BasicText(title, Modifier.weight(1f, fill = false).semantics { heading() }, glimType(18.sp, GlimType.TRACKING_TITLE, GlimType.strong, c.stoneText).copy(lineHeight = 24.sp))
        if (hint != null) Hint(hint)
    }
}

/** What the body cannot scroll any further moves the window instead. */
private class PullDown(private val slide: Slide) : NestedScrollConnection {
    private val moved get() = slide.down.value > 0f

    override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
        if (!moved || source != NestedScrollSource.UserInput) return Offset.Zero
        slide.drag(available.y)
        return available
    }

    override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
        if (available.y <= 0f || source != NestedScrollSource.UserInput) return Offset.Zero
        slide.drag(available.y)
        return available
    }

    override suspend fun onPreFling(available: Velocity): Velocity {
        if (!moved) return Velocity.Zero
        slide.drop(available.y)
        return available
    }
}

private const val AWAY = "away"

/** The least part of its sides a button in a [Foot] keeps. */
private const val LEAST = 0.65f

/** What a button takes beside its words: both sides, the glyph and the gap after it. */
private val BESIDE = GlimMetrics.btnPadX * 2 + 16.dp + GlimMetrics.btnGap

/** Draws everything [by] a factor smaller, except words. */
private class Snug(private val full: Density, private val by: Float) : Density {
    override val density = full.density * by
    override val fontScale = full.fontScale / by

    override fun TextUnit.toDp() = with(full) { toDp() } / by

    override fun Dp.toSp() = with(full) { (this@toSp * by).toSp() }
}

/**
 * The buttons of a window at its end, with [Drop] at the start. Where they do not fit side by side they draw in their
 * sides, and where that is not enough they stand one above the other.
 */
@Composable
fun Foot(modifier: Modifier = Modifier, buttons: @Composable () -> Unit) {
    val full = LocalDensity.current
    var by by remember { mutableFloatStateOf(1f) }
    val drawnIn: @Composable () -> Unit = { CompositionLocalProvider(LocalDensity provides if (by == 1f) full else Snug(full, by), buttons) }
    // The first set is only measured. It never asks its question, so how far the second draws in stays the same while that does.
    Layout(listOf(buttons, drawnIn), modifier.fillMaxWidth()) { (plain, items), constraints ->
        val width = constraints.maxWidth
        val gap = GlimMetrics.space4.roundToPx()
        val tall = GlimMetrics.btnHKey.roundToPx()
        val room = width - gap * max(0, items.size - 1)
        val over = plain.sumOf { it.minIntrinsicWidth(Constraints.Infinity) } - room
        val part = 1 - over / (BESIDE.toPx() * max(1, items.size))
        by = if (over <= 0 || part < LEAST) 1f else floor(part * 20) / 20
        val least = items.map { it.minIntrinsicWidth(Constraints.Infinity) }
        // A button likes to be wider than its words, but gives that up to stay beside the others.
        val wide = items.map { it.maxIntrinsicWidth(Constraints.Infinity) }.takeIf { it.sum() <= room } ?: least
        if (wide.sum() > room) {
            val placed = items.map { it.measure(Constraints(width, width, tall)) }
            return@Layout layout(width, placed.sumOf { it.height } + gap * (items.size - 1)) {
                var y = 0
                for (button in placed.asReversed()) {
                    button.placeRelative(0, y)
                    y += button.height + gap
                }
            }
        }
        val placed = items.mapIndexed { i, it -> it.measure(Constraints(wide[i], wide[i], tall)) }
        layout(width, placed.maxOfOrNull { it.height } ?: 0) {
            var x = width
            for (i in items.indices.reversed()) {
                x -= placed[i].width
                placed[i].placeRelative(if (items[i].layoutId == AWAY) 0 else x, 0)
                x -= gap
            }
        }
    }
}

/** The way to get rid of what a window shows, or to take it back. */
@Composable
fun Drop(label: String = t("Delete"), ask: String? = null, enabled: Boolean = true, glyph: GlimGlyphData = GlimGlyphs.trash, onClick: () -> Unit) =
    Btn(label, glyph, Modifier.layoutId(AWAY), ask = ask, enabled = enabled, onClick = onClick)

@Composable
fun Shut() = App.session.let { session -> Btn(t("Close"), GlimGlyphs.close) { session.close() } }

@Composable
fun BackBtn(onClick: () -> Unit) = Btn(t("Back"), GlimGlyphs.back, onClick = onClick)

/** The two buttons of a step that leads on to another. */
@Composable
fun ForwardFoot(back: () -> Unit, label: String, glyph: GlimGlyphData, enabled: Boolean = true, busy: Boolean = false, onForward: () -> Unit) {
    BackBtn(back)
    Btn(label, glyph, main = true, enabled = enabled, busy = busy, onClick = onForward)
}

/** The two buttons of a window that changes something. */
@Composable
fun SaveFoot(label: String = t("Save"), glyph: GlimGlyphData = GlimGlyphs.save, enabled: Boolean = true, busy: Boolean = false, onSave: () -> Unit) {
    val session = App.session
    Btn(t("Cancel"), GlimGlyphs.close) { session.close() }
    Btn(label, glyph, main = true, enabled = enabled, busy = busy, onClick = onSave)
}
