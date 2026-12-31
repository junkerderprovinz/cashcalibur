package cashcalibur.halleluja.design.ui.insights

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.data.toCategory
import cashcalibur.halleluja.design.logic.BAND_ROW
import cashcalibur.halleluja.design.logic.Band
import cashcalibur.halleluja.design.logic.Bands
import cashcalibur.halleluja.design.logic.Flow
import cashcalibur.halleluja.design.logic.NO_CATEGORY
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Range
import cashcalibur.halleluja.design.logic.bandsOf
import cashcalibur.halleluja.design.logic.currencySign
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.flowOf
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.nth
import cashcalibur.halleluja.design.logic.tint
import cashcalibur.halleluja.design.logic.whenOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.Hero
import cashcalibur.halleluja.design.ui.HeroLine
import cashcalibur.halleluja.design.ui.Tile
import cashcalibur.halleluja.design.ui.drawnTo
import cashcalibur.halleluja.design.ui.overview.MonthLine
import cashcalibur.halleluja.design.ui.overview.Series
import cashcalibur.halleluja.design.ui.overview.monthSteps
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.ui.tintAt
import cashcalibur.halleluja.design.ui.tintOf
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.parts
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.style
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.roundToLong

/** The places in the palette for what has no category of its own. */
private const val FIXED = 6
private const val DAILY = 1
private const val SAVED = 7

@Composable
internal fun FlowTop() {
    val session = App.session
    val books = App.books
    val shown = shownDays()
    val flow = remember(books, shown) { books.flowOf(shown) }
    val days = "when" to whenOf(shown)
    Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space5)) {
        val label = if (flow.left < 0) t("Overspent {when}", days) else if (shown.running) t("Probably left over {when}", days) else t("Left over {when}", days)
        Hero(label, money(abs(flow.left)), months = monthSteps(session.view.shownRange, session)) {
            HeroLine(if (flow.saved > 0) t("and {amount} set aside", "amount" to euros(flow.saved)) else t("nothing set aside"))
        }
        if (session.view.shownRange.isLong) MonthLine(listOf(Series(t("Income|all of it"), quiet = true) { books.flowOf(it).income }, Series(t("Spending")) { books.flowOf(it).out }))
    }
}

@Composable
internal fun FlowCards() {
    val books = App.books
    val shown = shownDays()
    val flow = remember(books, shown) { books.flowOf(shown) }
    Card(t("Where your money goes"), if (shown.to > Now.today) t("What is still to come in {month} is already counted.", "month" to monthName(Now.month)) else null, place = 0) {
        if (flow.income + flow.back + flow.own > 0) key(shown) { MoneyFlow(flow, shown) } else Empty(t("There was nothing in this period."))
    }
    Hundred(flow)
}

/** Where a part of the income went. One without a [tint] is money that was not spent on anything. */
private class Stream(val name: String, val sum: Long, val tint: Color? = null, val tile: @Composable () -> Unit, val onClick: (() -> Unit)? = null)

private const val MOST = 6

@Composable
private fun streams(flow: Flow, range: Range, all: Boolean, onAll: () -> Unit): List<Stream> {
    val session = App.session
    val books = App.books
    val shown = if (all || flow.spent.size <= MOST) flow.spent else flow.spent.take(MOST - 1)
    val rest = flow.spent.drop(shown.size)
    val save = books.data.categories.find { it.kind == Kind.Save }
    return buildList {
        for (part in shown) add(Stream(named(part.name ?: NO_CATEGORY), part.sum, books.category(part.name)?.let { tintOf(it.hue) }, { CategoryTile(part.name) }) { session.toCategory(part.name, range) })
        if (rest.isNotEmpty()) add(Stream(t("{n} more", "n" to rest.size), rest.sumOf { it.sum }, tile = { Tile(GlimGlyphs.viewList) }, onClick = onAll))
        if (flow.saved > 0) {
            val tint = if (save == null) tintAt(SAVED, App.look) else tintOf(save.hue)
            add(Stream(t("Set aside"), flow.saved, tint, { ArtTile("sparen") }, save?.let { { session.toCategory(it.name, range) } }))
        }
        if (flow.left > 0) add(Stream(t("Left over"), flow.left, tile = { ArtTile("geldbeutel") }))
    }
}

/** The income on the left, everything it went to on the right. Each band is as thick as its amount. */
@Composable
private fun MoneyFlow(flow: Flow, range: Range) {
    var all by rememberSaveable { mutableStateOf(false) }
    val streams = streams(flow, range, all) { all = true }
    val whole = flow.income + flow.back + flow.own
    val large = max(1f, LocalDensity.current.fontScale)
    val drawn = bandsOf(streams.map { it.sum }, whole, BAND_ROW * large)
    BasicText(origin(flow, range), Modifier.padding(bottom = 14.dp), GlimTextStep.Body.style(color = GlimTheme.colors.stoneTextSub))
    Row(Modifier.fillMaxWidth().height(drawn.height.dp)) {
        Trunk(drawn.trunk, own = drawn.trunk * flow.own / whole)
        Ribbons(drawn, streams.map { it.tint }, Modifier.weight(1f).fillMaxHeight())
        Column(Modifier.width(200.dp)) { streams.zip(drawn.bands) { stream, band -> StreamRow(stream, band) } }
    }
}

/** What there was to spend, with the part from savings below it. */
@Composable
private fun RowScope.Trunk(tall: Float, own: Float) = Column(Modifier.align(Alignment.CenterVertically).width(10.dp).height(tall.dp).clip(RoundedCornerShape(topStart = 4.dp, bottomStart = 4.dp))) {
    val c = GlimTheme.colors
    Box(Modifier.fillMaxWidth().height((tall - own).dp).background(c.stoneTextSub))
    if (own > 0) Box(Modifier.fillMaxSize().padding(top = 2.dp).background(c.stoneTextMuted.copy(alpha = 0.6f)))
}

@Composable
private fun Ribbons(drawn: Bands, tints: List<Color?>, modifier: Modifier) {
    val c = GlimTheme.colors
    val shown = drawnTo(1f)
    Canvas(modifier) {
        clipRect(right = size.width * shown.value) {
            drawn.bands.zip(tints) { band, tint ->
                val (from, to, thick) = listOf(band.from, band.to, band.thick).map { it.dp.toPx() }
                val half = size.width / 2
                val path = Path().apply {
                    moveTo(0f, from)
                    cubicTo(half, from, half, to, size.width, to)
                    lineTo(size.width, to + thick)
                    cubicTo(half, to + thick, half, from + thick, 0f, from + thick)
                    close()
                }
                drawPath(path, tint ?: c.stoneTextMuted, if (tint == null) 0.26f else 0.38f)
                // Thick bands keep a gap to each other, which would swallow a thin one.
                if (band.thick > 10) drawPath(path, c.stoneSurface, style = Stroke(2.dp.toPx()))
            }
        }
    }
}

@Composable
private fun StreamRow(stream: Stream, band: Band) {
    val c = GlimTheme.colors
    val press = if (stream.onClick == null) Modifier.semantics(mergeDescendants = true) {} else Modifier.tap(onClick = stream.onClick)
    Row(Modifier.fillMaxWidth().height(band.tall.dp).then(press), Arrangement.spacedBy(GlimMetrics.space5), Alignment.CenterVertically) {
        Box(Modifier.size(10.dp, band.thick.dp).background(stream.tint ?: c.stoneTextMuted, RoundedCornerShape(topEnd = 4.dp, bottomEnd = 4.dp)))
        stream.tile()
        Column(Modifier.weight(1f)) {
            GlimText(stream.name, weight = GlimType.medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Figure(euros(stream.sum), size = 13.sp, weight = GlimType.regular, color = c.stoneTextSub)
        }
    }
}

/** What there was to spend, in a sentence whose sums stand out. */
@Composable
private fun origin(flow: Flow, range: Range): AnnotatedString {
    val strong = SpanStyle(GlimTheme.colors.stoneText, fontWeight = GlimType.strong, fontFeatureSettings = "tnum")
    fun sum(cents: Long) = AnnotatedString(euros(cents), strong)
    val books = App.books
    val salary = books.payday.takeIf { books.paid && range.to >= it.day }
    val amount = "amount" to sum(flow.income)
    val income = if (salary == null) filled("{amount} of income", amount) else filled("{amount} of income, with your salary on the {day}", amount, "day" to AnnotatedString(nth(salary.day.substring(8).toInt())))
    val (back, own) = listOf("back" to sum(flow.back), "own" to sum(flow.own))
    return when {
        flow.back > 0 && flow.own > 0 -> filled("{income}, another {back} in refunds and {own} from savings", "income" to income, back, own)
        flow.back > 0 -> filled("{income}, and another {back} in refunds", "income" to income, back)
        flow.own > 0 -> filled("{income}, and another {own} from savings", "income" to income, own)
        else -> income
    }
}

private fun filled(message: String, vararg values: Pair<String, AnnotatedString>): AnnotatedString = buildAnnotatedString {
    val known = values.toMap()
    parts(message).forEachIndexed { i, part -> if (i % 2 == 0) append(part) else append(known.getValue(part)) }
}

/** What every hundred that came in went to. */
@Composable
private fun Hundred(flow: Flow) {
    val look = App.look
    val list = listOf(
        Triple(t("Contracts"), flow.fixed, tintAt(FIXED, look)),
        Triple(t("Everything else"), flow.out - flow.fixed, tintAt(DAILY, look)),
        Triple(t("Set aside"), flow.saved, tintAt(SAVED, look)),
        Triple(t("Left over|of a hundred"), flow.left, GlimTheme.colors.stoneSurface3),
    ).filter { it.second > 0 }
    if (list.isEmpty()) return
    val whole = list.sumOf { it.second }.toFloat()
    val currency = "currency" to currencySign()
    val hint = when {
        flow.left < 0 -> t("Based on everything you spent. That was more than your income.")
        flow.own > 0 -> t("How every 100 {currency} from income and savings is split.", currency)
        else -> t("How every 100 {currency} of your income is split.", currency)
    }
    Card(t("Out of 100 {currency}", currency), hint, place = 1) {
        Row(Modifier.fillMaxWidth().padding(bottom = 14.dp).height(24.dp).clip(RoundedCornerShape(4.dp)), Arrangement.spacedBy(2.dp)) {
            for ((_, sum, tint) in list) Box(Modifier.weight(max(THINNEST, sum / whole)).fillMaxHeight().background(tint))
        }
        for ((name, sum, tint) in list) {
            Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}.padding(vertical = GlimMetrics.space3), Arrangement.spacedBy(GlimMetrics.space5), Alignment.CenterVertically) {
                Box(Modifier.size(12.dp).background(tint, RoundedCornerShape(4.dp)))
                GlimText(name, Modifier.weight(1f))
                Figure(euros((sum / whole * 100_00).roundToLong()))
            }
        }
    }
}

/** The share of the bar below which a part could not be seen. */
private const val THINNEST = 0.013f
