package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.logic.Share
import cashcalibur.halleluja.design.logic.Slice
import cashcalibur.halleluja.design.logic.arcsOf
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.percentOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.drawnTo
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.ui.tintAt
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import kotlin.math.PI
import kotlin.math.atan2

private const val GAP = 2.2f
private const val LINE = 13f

@Composable
private fun Share.tint(): Color = hue?.let { tintAt(it, App.look) } ?: GlimTheme.colors.stoneTextMuted

/** Everything there is, by kind. A tap on a part or its line puts it into the middle. */
@Composable
internal fun Donut(modifier: Modifier = Modifier) {
    val books = App.books
    val parts = books.worthByKind
    val whole = parts.sumOf { it.sum }
    var at: Share? by rememberSaveable { mutableStateOf(null) }
    val label = t("Net worth by type")
    val toggle = { share: Share -> at = if (at == share) null else share }
    Row(modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
        Ring(parts, at, toggle) {
            val here = parts.find { it.share == at }
            Figure(if (here == null) euros(books.worth) else percentOf(here.sum, whole), size = 18.sp, weight = GlimType.strong)
            GlimText(here?.share?.label ?: t("in total"), step = GlimTextStep.Meta, color = GlimTheme.colors.stoneTextSub, textAlign = TextAlign.Center)
        }
        Column(Modifier.weight(1f).semantics { contentDescription = label }) {
            for (part in parts) Key(part, percentOf(part.sum, whole), part.share == at) { toggle(part.share) }
            for (part in books.overdrawnKinds) Key(part, null, on = false, onClick = null)
        }
    }
}

@Composable
private fun Ring(parts: List<Slice>, at: Share?, onPick: (Share) -> Unit, middle: @Composable ColumnScope.() -> Unit) {
    val arcs = remember(parts) { arcsOf(parts.map { it.sum }, GAP) }
    val tints = parts.map { it.share.tint() }
    val bare = GlimTheme.colors.stoneSurface2
    val pick by rememberUpdatedState(onPick)
    val drawn = drawnTo(1f)
    Box(
        Modifier.size(152.dp).clearAndSetSemantics {}.pointerInput(arcs, parts) {
            detectTapGestures { tap ->
                val out = tap - Offset(size.width / 2f, size.height / 2f)
                if (out.getDistance() < size.width * 0.3f) return@detectTapGestures
                val angle = (atan2(out.y, out.x) * 180 / PI.toFloat() + 450) % 360
                arcs.indexOfLast { it.start <= angle }.takeIf { it >= 0 }?.let { pick(parts[it].share) }
            }
        },
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.matchParentSize()) {
            val line = LINE / 100 * size.width
            val inset = Offset(line / 2 + size.width * 0.015f, line / 2 + size.width * 0.015f)
            val ring = Size(size.width - inset.x * 2, size.height - inset.y * 2)
            if (arcs.isEmpty()) drawArc(bare, 0f, 360f, false, inset, ring, style = Stroke(line))
            arcs.forEachIndexed { i, arc ->
                val dim = at != null && at != parts[i].share
                drawArc(tints[i], arc.start * drawn.value - 90, arc.sweep * drawn.value, false, inset, ring, if (dim) 0.3f else 1f, Stroke(line))
            }
        }
        Column(Modifier.width(96.dp), horizontalAlignment = Alignment.CenterHorizontally, content = middle)
    }
}

/** A line of the key. One that is overdrawn has no part in the ring and cannot be picked. */
@Composable
private fun Key(part: Slice, share: String?, on: Boolean, onClick: (() -> Unit)?) {
    val c = GlimTheme.colors
    val press = if (onClick == null) Modifier.semantics(mergeDescendants = true) {} else Modifier.tap(onClick = onClick).semantics { selected = on }
    Row(
        press
            .fillMaxWidth()
            .heightIn(min = 44.dp)
            .glimSurface(if (on) c.stoneSurface2 else Color.Transparent, glimOutline(c.shape.control))
            .padding(start = if (onClick == null) 30.dp else 8.dp, end = 8.dp, top = 2.dp, bottom = 2.dp),
        Arrangement.spacedBy(GlimMetrics.space5),
        Alignment.CenterVertically,
    ) {
        if (onClick != null) Box(Modifier.size(12.dp).glimSurface(part.share.tint(), glimOutline(4f)))
        Column(Modifier.weight(1f)) {
            GlimText(part.share.label, weight = GlimType.medium)
            if (share != null) GlimText(share, step = GlimTextStep.Meta, color = c.stoneTextSub)
        }
        Figure(euros(part.sum), weight = GlimType.strong)
    }
}
