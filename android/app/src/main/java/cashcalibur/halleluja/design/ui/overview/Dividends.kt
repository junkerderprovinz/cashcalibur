package cashcalibur.halleluja.design.ui.overview

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Payout
import cashcalibur.halleluja.design.logic.farMonth
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.monthShort
import cashcalibur.halleluja.design.logic.nextPayout
import cashcalibur.halleluja.design.logic.paidLine
import cashcalibur.halleluja.design.logic.paidOut
import cashcalibur.halleluja.design.logic.two
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Aside
import cashcalibur.halleluja.design.ui.Bar
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.pace
import cashcalibur.halleluja.design.ui.paced
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType

/** What the shares of one depot have paid out this year. */
@Composable
fun Dividends(a: Account) = Card(t("Dividends"), place = 3) {
    val session = App.session
    val books = App.books
    val mine = books.positionsOf(a)
    val paid = mine.associateWith { books.paidOut(among = listOf(it)) }
    val now = books.paidOut(among = mine)
    val best = paid.values.maxOrNull()?.coerceAtLeast(1) ?: 1
    Figure(money(now), size = 28.sp, weight = GlimType.strong, tracking = -0.02f)
    GlimText(paidLine(now, books.paidOut((Now.year.toInt() - 1).toString(), mine)), Modifier.padding(bottom = 14.dp), GlimTextStep.Subline, color = GlimTheme.colors.stoneTextSub)
    Months(List(12) { i -> "${Now.year}-${two(i + 1)}".let { Payout(it, books.paidOut(it, mine).coerceAtLeast(0)) } })
    Rows {
        for ((p, sum) in paid) {
            if (p.pieces != 0.0 || sum != 0L) ListRow(p.name, value = money(sum), below = { Bar(sum / best.toDouble(), Modifier.padding(top = 7.dp)) }) { session.open(Sheet.PositionCard(p.id)) }
        }
    }
    NextPayout(books.nextPayout(if (a.archived) emptyList() else mine))
}

@Composable
internal fun NextPayout(next: Payout?) {
    if (next != null) Aside(t("Another {sum} is expected in {month}.", "sum" to money(next.sum), "month" to farMonth(next.month)), Modifier.padding(top = 10.dp))
}

/** What came in each month, as bars. */
@Composable
private fun Months(months: List<Payout>) {
    val c = GlimTheme.colors
    val motion = GlimTheme.motion
    val top = months.maxOf { it.sum }.coerceAtLeast(1)
    val said = months.filter { it.sum > 0 }.joinToString(", ") { "${monthName(it.month)} ${money(it.sum)}" }.ifEmpty { t("No payout yet") }
    val grown = remember { Animatable(if (motion.pace.pop == 0) 1f else 0f) }
    LaunchedEffect(Unit) { grown.animateTo(1f, paced(motion.pace.pop, motion.spring)) }
    Row(Modifier.fillMaxWidth().padding(start = 4.dp, end = 4.dp, bottom = 10.dp).clearAndSetSemantics { contentDescription = said }, Arrangement.spacedBy(6.dp)) {
        for ((month, sum) in months) {
            Column(Modifier.weight(1f), Arrangement.spacedBy(4.dp), Alignment.CenterHorizontally) {
                Box(
                    Modifier.widthIn(max = 44.dp).fillMaxWidth().height(56.dp).clipToBounds().drawBehind {
                        val high = (size.height * sum / top).coerceAtLeast(3.dp.toPx()) * grown.value
                        val round = 4.dp.toPx()
                        drawRoundRect(if (sum > 0) c.accent else c.stoneSurface3, Offset(0f, size.height - high), Size(size.width, high + round), CornerRadius(round))
                    },
                )
                Words(monthShort(month).take(1), 13, strong = sum > 0)
            }
        }
    }
}
