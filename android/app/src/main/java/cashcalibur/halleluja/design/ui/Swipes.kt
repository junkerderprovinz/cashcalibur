package cashcalibur.halleluja.design.ui

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import kotlin.math.roundToInt

class SwipePage(val id: String, val name: String, val body: @Composable () -> Unit)

private val SIDE = 12.dp
private val BRIM = 4.dp

/** The height of the page in view, or one between the two that are while a finger moves them. */
private fun PagerState.height(heights: Map<String, Int>, ids: List<String>): Int? {
    val at = (currentPage + currentPageOffsetFraction).coerceIn(0f, maxOf(ids.lastIndex, 0).toFloat())
    val left = heights[ids.getOrNull(at.toInt())]
    val right = heights[ids.getOrNull(at.toInt() + 1)] ?: left
    val from = left ?: right ?: return null
    return (from + ((right ?: from) - from) * (at % 1)).roundToInt()
}

/** Pages side by side to swipe through, with their names below. The strip runs to the edges of the screen and is as high as the page in view. */
@Composable
fun Swipes(pages: List<SwipePage>, at: String, modifier: Modifier = Modifier, onAt: (String) -> Unit) {
    val ids = pages.map { it.id }
    val now = ids.indexOf(at).coerceAtLeast(0)
    val still = GlimTheme.motion.pace.pageMs == 0
    val state = rememberPagerState(now) { pages.size }
    val heights = remember { mutableStateMapOf<String, Int>() }
    val told by rememberUpdatedState { page: Int -> pages.getOrNull(page)?.id?.let { if (it != at) onAt(it) } }
    LaunchedEffect(now) {
        if (state.currentPage != now) if (still) state.scrollToPage(now) else state.animateScrollToPage(now)
    }
    LaunchedEffect(state) {
        var first = true
        snapshotFlow { state.settledPage }.collect {
            if (!first) told(it)
            first = false
        }
    }
    Column(modifier.fillMaxWidth(), Arrangement.spacedBy(GlimMetrics.space5)) {
        CompositionLocalProvider(LocalInStrip provides true) {
            HorizontalPager(
                state,
                Modifier.layout { measurable, constraints ->
                    val wide = constraints.maxWidth + SIDE.roundToPx() * 2
                    val height = state.height(heights, ids)
                    val placeable = measurable.measure(if (height == null) constraints.copy(minWidth = wide, maxWidth = wide) else Constraints.fixed(wide, height))
                    val brim = BRIM.roundToPx()
                    layout(constraints.maxWidth, (placeable.height - brim * 2).coerceAtLeast(0)) { placeable.place(-SIDE.roundToPx(), -brim) }
                },
                key = { ids[it] },
                verticalAlignment = Alignment.Top,
            ) { page ->
                val shown = pages[page]
                Box(
                    Modifier
                        .wrapContentHeight(Alignment.Top, unbounded = true)
                        .onSizeChanged { heights[shown.id] = it.height }
                        .padding(horizontal = SIDE, vertical = BRIM),
                ) { shown.body() }
            }
        }
        Dots(pages, now, onAt)
    }
}

@Composable
private fun Dots(pages: List<SwipePage>, now: Int, onAt: (String) -> Unit) {
    val c = GlimTheme.colors
    val label = t("View")
    Row(
        Modifier.fillMaxWidth().selectableGroup().semantics { contentDescription = label },
        Arrangement.spacedBy(GlimMetrics.space2, Alignment.CenterHorizontally),
    ) {
        pages.forEachIndexed { i, page ->
            val on = i == now
            val width by animateDpAsState(if (on) 20.dp else 8.dp, tween(GlimTheme.motion.controlDur), label = "dot")
            Row(
                Modifier.heightIn(min = 44.dp).tap(role = Role.Tab) { onAt(page.id) }.semantics { selected = on }.padding(horizontal = GlimMetrics.space6),
                Arrangement.spacedBy(GlimMetrics.space4),
                Alignment.CenterVertically,
            ) {
                Box(Modifier.size(width, 8.dp).glimSurface(if (on) c.accent else c.stoneTextMuted, glimOutline(4f)))
                GlimText(page.name, step = GlimTextStep.Subline, weight = if (on) GlimType.strong else GlimType.medium, color = if (on) c.stoneText else c.stoneTextSub)
            }
        }
    }
}
