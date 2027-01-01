package cashcalibur.halleluja.design.ui.insights

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Measure
import cashcalibur.halleluja.design.logic.Slide
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.monthSlides
import cashcalibur.halleluja.design.logic.ownFigure
import cashcalibur.halleluja.design.logic.yearSlides
import cashcalibur.halleluja.design.logic.yearToShow
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Bar
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.Picture
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.Tinted
import cashcalibur.halleluja.design.ui.overview.Glad
import cashcalibur.halleluja.design.ui.pace
import cashcalibur.halleluja.design.ui.paced
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.ui.tintOf
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType
import kotlinx.coroutines.launch

@Composable
fun YearReview() {
    val books = App.books
    Review(t("Your year {year}", "year" to books.yearToShow), remember(books) { books.yearSlides(books.yearToShow) })
}

@Composable
fun MonthReview(month: String) {
    val books = App.books
    Review(t("Your {month}", "month" to monthName(month)), remember(books, month) { books.monthSlides(month) })
}

/** Pictures to swipe through, one thought on each. */
@Composable
private fun Review(label: String, slides: List<Slide>) {
    val session = App.session
    val scope = rememberCoroutineScope()
    val pager = rememberPagerState { slides.size }
    val still = GlimTheme.motion.pace.pageMs == 0
    val at = pager.currentPage
    fun turn(to: Int) = scope.launch { if (still) pager.scrollToPage(to) else pager.animateScrollToPage(to) }
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        Column(Modifier.widthIn(max = 544.dp).fillMaxSize()) {
            Steps(slides.size, at) { turn(it) }
            HorizontalPager(pager, Modifier.weight(1f).semantics { contentDescription = label }, key = { slides[it].id }) { i -> SlideView(slides[i], isFirst = i == 0, isShown = i == at) }
            Row(Modifier.padding(GlimMetrics.space4), Arrangement.spacedBy(GlimMetrics.space4)) {
                val isLast = at == slides.lastIndex
                Btn(t("Back"), GlimGlyphs.back, Modifier.weight(1f), enabled = at > 0) { turn(at - 1) }
                Btn(if (isLast) t("Done") else t("Continue"), if (isLast) GlimGlyphs.check else GlimGlyphs.forward, Modifier.weight(1f), main = true) { if (isLast) session.view.go(Page.Overview) else turn(at + 1) }
            }
        }
    }
}

@Composable
private fun Steps(count: Int, at: Int, onPick: (Int) -> Unit) {
    val c = GlimTheme.colors
    val label = t("Pages")
    Row(Modifier.fillMaxWidth().padding(horizontal = GlimMetrics.space4).selectableGroup().semantics { contentDescription = label }) {
        repeat(count) { i ->
            Box(
                Modifier.weight(1f).height(44.dp).tap(name = t("Page {n} of {count}", "n" to i + 1, "count" to count)) { onPick(i) }.semantics { selected = i == at }.padding(horizontal = 2.dp),
                contentAlignment = Alignment.Center,
            ) { Box(Modifier.fillMaxWidth().height(4.dp).glimSurface(if (i <= at) c.accent else c.stoneSurface3, glimOutline(2f))) }
        }
    }
}

private const val LONG = 14

@Composable
private fun SlideView(s: Slide, isFirst: Boolean, isShown: Boolean) = Tinted(tintOf(s.tint)) {
    val c = GlimTheme.colors
    val motion = GlimTheme.motion
    val near by animateFloatAsState(if (isShown) 1f else 0f, paced(motion.pace.pageMs, motion.spring), label = "near")
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 12.dp),
        Arrangement.spacedBy(GlimMetrics.space3, Alignment.CenterVertically),
        Alignment.CenterHorizontally,
    ) {
        Box(
            Modifier
                .padding(bottom = 14.dp)
                .widthIn(max = 240.dp)
                .fillMaxWidth(0.62f)
                .aspectRatio(1f)
                .graphicsLayer {
                    scaleX = 0.86f + 0.14f * near
                    scaleY = scaleX
                    alpha = 0.4f + 0.6f * near
                }
                .background(Brush.radialGradient(0.55f to c.accentSoft, 1f to Color.Transparent), CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            val me = App.books.ownFigure
            if (isFirst && me != null) Glad(me, s.art, leaps = true) else Picture(s.art, Modifier.fillMaxSize(), s.big, letterSize = 96.sp)
        }
        GlimText(s.over, step = GlimTextStep.Section, color = c.stoneTextSub, textAlign = TextAlign.Center)
        val size = if (s.big.length > LONG) 34.sp else 48.sp
        BasicText(s.big, Modifier.semantics { heading() }, glimType(size, -0.03f, FontWeight.Bold, c.stoneText).copy(lineHeight = size * 1.1f, textAlign = TextAlign.Center))
        Said(s.text, Modifier.widthIn(max = 384.dp).padding(top = GlimMetrics.space3), TextAlign.Center)
        if (s.bars.isNotEmpty()) SlideBars(s.bars)
        s.explains?.let { month ->
            val session = App.session
            Btn(t("Explain this"), Glyphs.ki, Modifier.padding(top = GlimMetrics.space4)) { session.open(Sheet.KiMonth(month)) }
        }
    }
}

@Composable
private fun SlideBars(bars: List<Measure>) = Column(Modifier.padding(top = GlimMetrics.space8).widthIn(max = 320.dp).fillMaxWidth(), Arrangement.spacedBy(GlimMetrics.space6)) {
    for (bar in bars) {
        Column(Modifier.semantics(mergeDescendants = true) {}, Arrangement.spacedBy(GlimMetrics.space2)) {
            Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space6)) {
                GlimText(bar.name, Modifier.weight(1f))
                Figure(euros(bar.sum), weight = GlimType.strong)
            }
            Bar(bar.share, tint = bar.tint?.let { tintOf(it) })
        }
    }
}
