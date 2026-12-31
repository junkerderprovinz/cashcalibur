package cashcalibur.halleluja.design.ui.overview

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitLongPressOrCancellation
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import cashcalibur.halleluja.design.logic.Places
import io.github.junkerderprovinz.glimstone.GlimTheme
import kotlinx.coroutines.launch

/** How much of the page around the finger stays in view while a part is dragged. */
private val EDGE = 90.dp

/** The parts of a column in one order, while one of them is held and dragged. A new order starts with a new one of these. */
internal class Reorder(private val ids: List<String>, private val heights: MutableMap<String, Float>, private val gap: Float, private val onMove: (from: Int, to: Int) -> Unit) {
    private val places get() = Places(ids.map { heights[it] ?: 0f }, gap)

    /** The part that is out of its place, or -1. */
    var held by mutableIntStateOf(-1)
        private set
    var isDragged by mutableStateOf(false)
        private set
    var offset by mutableFloatStateOf(0f)
        private set
    private var to by mutableIntStateOf(-1)

    fun measured(i: Int, height: Int) {
        heights[ids[i]] = height.toFloat()
    }

    fun take(i: Int) {
        held = i
        to = i
        offset = 0f
        isDragged = true
    }

    fun drag(by: Float) {
        offset = by
        to = places.landing(held, by)
    }

    fun room(i: Int): Float = if (held < 0) 0f else places.room(i, held, to)

    /** Lets the part slide into its new place before the order changes. */
    suspend fun drop(ms: Int) {
        isDragged = false
        animate(offset, places.way(held, to), animationSpec = tween(ms)) { at, _ -> offset = at }
        if (to == held) held = -1 else onMove(held, to)
    }
}

@Composable
internal fun rememberReorder(ids: List<String>, gap: Dp, onMove: (from: Int, to: Int) -> Unit): Reorder {
    val move by rememberUpdatedState(onMove)
    val space = with(LocalDensity.current) { gap.toPx() }
    val heights = remember { mutableMapOf<String, Float>() }
    return remember(ids, space) { Reorder(ids, heights, space) { from, to -> move(from, to) } }
}

/** The part at the place [i] of a column, which changes places once it is held and dragged. */
@Composable
internal fun Movable(order: Reorder, i: Int, content: @Composable () -> Unit) {
    val ms = GlimTheme.motion.controlDur
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    val edge = with(LocalDensity.current) { EDGE.toPx() }
    val view = remember { BringIntoViewRequester() }
    val spot = remember { arrayOfNulls<LayoutCoordinates>(1) }
    val finger = remember { floatArrayOf(0f, 0f) }
    val isHeld = order.held == i
    val shift = remember(order) { Animatable(0f) }
    val room = order.room(i)
    LaunchedEffect(order, room) { shift.animateTo(room, tween(ms)) }
    // The page scrolls under a finger that rests near its edge, so the way is taken anew with every frame.
    if (isHeld && order.isDragged) {
        LaunchedEffect(order) {
            fun fingerHere() = finger[1] - (spot[0]?.takeIf { it.isAttached }?.positionInWindow()?.y ?: 0f)
            launch {
                while (true) {
                    withFrameNanos {}
                    order.drag(fingerHere() - finger[0])
                }
            }
            while (true) {
                val y = fingerHere()
                view.bringIntoView(Rect(0f, y - edge, 1f, y + edge))
                withFrameNanos {}
            }
        }
    }
    Box(
        Modifier
            .zIndex(if (isHeld) 1f else 0f)
            .onSizeChanged { order.measured(i, it.height) }
            .onGloballyPositioned { spot[0] = it }
            .bringIntoViewRequester(view)
            .pointerInput(order, i) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    val held = awaitLongPressOrCancellation(down.id) ?: return@awaitEachGesture
                    fun follow(y: Float) {
                        finger[1] = spot[0]?.localToWindow(Offset(0f, y))?.y ?: y
                    }
                    finger[0] = held.position.y
                    follow(held.position.y)
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    order.take(i)
                    try {
                        // Taken before anything inside the part sees it, so that letting go is no tap on it.
                        while (true) {
                            val change = awaitPointerEvent(PointerEventPass.Initial).changes.find { it.id == held.id } ?: break
                            follow(change.position.y)
                            change.consume()
                            if (!change.pressed) break
                        }
                    } finally {
                        scope.launch { order.drop(ms) }
                    }
                }
            }
            .graphicsLayer {
                translationY = if (isHeld) order.offset else shift.value
                if (isHeld && order.isDragged) {
                    scaleX = 1.02f
                    scaleY = 1.02f
                }
            },
        propagateMinConstraints = true,
    ) { content() }
}
