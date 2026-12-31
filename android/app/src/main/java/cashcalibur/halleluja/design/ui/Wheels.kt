package cashcalibur.halleluja.design.ui

import androidx.compose.foundation.gestures.snapping.rememberSnapFlingBehavior
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.dayWithin
import cashcalibur.halleluja.design.logic.daysIn
import cashcalibur.halleluja.design.logic.daysInYearly
import cashcalibur.halleluja.design.logic.endAt
import cashcalibur.halleluja.design.logic.longDay
import cashcalibur.halleluja.design.logic.nth
import cashcalibur.halleluja.design.logic.startAt
import cashcalibur.halleluja.design.logic.stepped
import cashcalibur.halleluja.design.logic.yearDay
import cashcalibur.halleluja.design.words.Words
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType
import io.github.junkerderprovinz.glimstone.isLight
import java.time.Month
import java.time.format.TextStyle

private val TALL = 44.dp
private val RAISED = Color(0xFF57534A)

/** Keeps the page still while a wheel is at its end. */
private object Contained : NestedScrollConnection {
    override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource) = available
    override suspend fun onPostFling(consumed: Velocity, available: Velocity) = available
}

private val LazyListState.middle: Int
    get() = firstVisibleItemIndex + if (firstVisibleItemScrollOffset * 2 > (layoutInfo.visibleItemsInfo.firstOrNull()?.size ?: 0)) 1 else 0

/** One column that rolls. The entry in the middle is the chosen one. */
@Composable
private fun Wheel(label: String, items: List<String>, at: Int, modifier: Modifier = Modifier, words: List<String> = items, chosen: TextUnit = 17.sp, onPick: (Int) -> Unit) {
    val c = GlimTheme.colors
    val still = GlimTheme.motion.pace.pageMs == 0
    val state = rememberLazyListState(at)
    var turns by remember { mutableIntStateOf(0) }
    val pick by rememberUpdatedState { i: Int ->
        val to = i.coerceIn(items.indices)
        if (to != at) onPick(to)
        turns++
    }
    LaunchedEffect(state) {
        var rolled = false
        snapshotFlow { state.isScrollInProgress }.collect { rolling ->
            if (rolled && !rolling) pick(state.middle)
            rolled = rolling
        }
    }
    // Runs after every turn, so a day that cannot be chosen rolls back to the one that counts.
    LaunchedEffect(at, items.size, turns) {
        if (state.firstVisibleItemIndex == at && state.firstVisibleItemScrollOffset == 0) return@LaunchedEffect
        if (still) state.scrollToItem(at) else state.animateScrollToItem(at)
    }
    LazyColumn(
        modifier
            .height(TALL * 3)
            .nestedScroll(Contained)
            .graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
            .drawWithContent {
                drawContent()
                drawRect(Brush.verticalGradient(0f to Color.Transparent, 0.38f to Color.Black, 0.62f to Color.Black, 1f to Color.Transparent), blendMode = BlendMode.DstIn)
            }
            .clearAndSetSemantics {
                contentDescription = label
                stateDescription = words.getOrElse(at) { "" }
                progressBarRangeInfo = ProgressBarRangeInfo(at.toFloat(), 0f..maxOf(items.lastIndex, 1).toFloat(), maxOf(items.size - 2, 0))
                setProgress { to ->
                    pick(stepped(to, at))
                    true
                }
            },
        state,
        PaddingValues(vertical = TALL),
        flingBehavior = rememberSnapFlingBehavior(state),
    ) {
        items(items.size) { i ->
            Box(Modifier.fillMaxWidth().height(TALL).tap { pick(i) }, contentAlignment = Alignment.Center) {
                val on = i == at
                BasicText(items[i], style = glimType(if (on) chosen else 16.sp, GlimType.TRACKING_BODY, if (on) GlimType.strong else GlimType.regular, if (on) c.stoneText else c.stoneTextSub), maxLines = 1)
            }
        }
    }
}

/** The ground of a few wheels, with the raised strip on which the chosen entries lie. */
@Composable
private fun Drum(side: Int = 0, wheels: @Composable RowScope.() -> Unit) {
    val c = GlimTheme.colors
    Box(Modifier.fillMaxWidth().height(TALL * 3).glimSurface(c.stoneSurface2, glimOutline(c.shape.card)), contentAlignment = Alignment.Center) {
        Box(Modifier.fillMaxWidth().padding(horizontal = 6.dp).height(TALL).glimSurface(if (c.isLight) Color.White else RAISED, glimOutline(c.shape.control), GlimTheme.lighting.raised))
        Row(Modifier.padding(horizontal = side.dp), Arrangement.spacedBy(if (side == 0) GlimMetrics.space2 else 0.dp), content = wheels)
    }
}

@Composable
private fun monthNames(): List<String> = remember(Words.language) { Month.entries.map { it.getDisplayName(TextStyle.FULL_STANDALONE, Words.language.locale) } }

/** Day, month and year side by side. Without a [first] day they begin with the first month that has bookings. A [slim] one leaves room for another beside it. */
@Composable
fun DateWheels(name: String, value: String, last: String, modifier: Modifier = Modifier, first: String? = null, slim: Boolean = false, onPick: (String) -> Unit) {
    val c = GlimTheme.colors
    val from = first ?: App.books.firstDay
    val (year, month, day) = value.split('-').map(String::toInt)
    val years = (from.take(4).toInt()..maxOf(from, last).take(4).toInt()).toList()
    val months = monthNames()
    val named = "$name, ${longDay(value)}"
    fun put(year: Int, month: Int, day: Int) = onPick(dayWithin(year, month, day, from, last))
    Column(modifier) {
        Row(
            Modifier.fillMaxWidth().padding(bottom = GlimMetrics.space4).clearAndSetSemantics {
                heading()
                contentDescription = named
            },
            Arrangement.spacedBy(GlimMetrics.space6, Alignment.End),
            Alignment.CenterVertically,
        ) {
            BasicText(name, Modifier.weight(1f), glimType(15.sp, GlimType.TRACKING_BODY, GlimType.strong, c.stoneText))
            if (!slim) BasicText(longDay(value), style = glimType(13.sp, GlimType.TRACKING_BODY, GlimType.medium, c.stoneTextSub))
        }
        Drum(if (slim) 8 else 0) {
            val size = if (slim) 16.sp else 17.sp
            Wheel(t("{name}, day", "name" to name), List(daysIn(value.take(7))) { nth(it + 1) }, day - 1, Modifier.weight(if (slim) 4f else 3f), chosen = size) { put(year, month, it + 1) }
            Wheel(t("{name}, month", "name" to name), if (slim) months.map { it.take(3) } else months, month - 1, Modifier.weight(if (slim) 4f else 5f), months, size) { put(year, it + 1, day) }
            Wheel(t("{name}, year", "name" to name), years.map(Int::toString), years.indexOf(year).coerceAtLeast(0), Modifier.weight(if (slim) 5f else 4f), chosen = size) { put(years[it], month, day) }
        }
    }
}

/** A day that comes around every year, as "03-15". */
@Composable
fun YearDayWheels(name: String, value: String, onPick: (String) -> Unit) {
    val (month, day) = value.split('-').map(String::toInt)
    Drum {
        Wheel(t("{name}, day", "name" to name), List(daysInYearly(month)) { nth(it + 1) }, day - 1, Modifier.weight(3f)) { onPick(yearDay(month, it + 1)) }
        Wheel(t("{name}, month", "name" to name), monthNames(), month - 1, Modifier.weight(5f)) { onPick(yearDay(it + 1, day)) }
    }
}

/** The end never lies before the beginning: the other one comes along. */
@Composable
fun RangeWheels(from: String, to: String, modifier: Modifier = Modifier, first: String? = null, last: String = Now.today, onPick: (from: String, to: String) -> Unit) =
    Row(modifier.fillMaxWidth(), Arrangement.spacedBy(GlimMetrics.space6)) {
        DateWheels(t("Start"), from, last, Modifier.weight(1f), first, slim = true) { startAt(it, to).let { (a, b) -> onPick(a, b) } }
        DateWheels(t("End"), to, last, Modifier.weight(1f), first, slim = true) { endAt(from, it).let { (a, b) -> onPick(a, b) } }
    }
