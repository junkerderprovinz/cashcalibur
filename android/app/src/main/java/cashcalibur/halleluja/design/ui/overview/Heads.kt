package cashcalibur.halleluja.design.ui.overview

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Expected
import cashcalibur.halleluja.design.data.Head
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Books
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.Hero
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SwipePage
import cashcalibur.halleluja.design.ui.Swipes
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimType
import kotlin.math.abs

/** The free amount in the three ways to look at it. */
@Composable
internal fun Heads() {
    val phone = App.phone
    Swipes(
        listOf(
            SwipePage(Head.Road.id, t("Road")) { RoadHead() },
            SwipePage(Head.Glass.id, t("Coin jar")) { JarHead() },
            SwipePage(Head.Circle.id, t("Circle")) { CircleHead() },
        ),
        phone.head.id,
    ) { id -> phone.head = Head.entries.first { it.id == id } }
}

@Composable
internal fun HeadFrame(content: @Composable () -> Unit) = Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) { content() }

/** The free amount with what it is made of. The whole block opens the explanation. */
@Composable
internal fun FreeFigure(label: String, value: Long, line: String) {
    val session = App.session
    val free = App.books.free
    Hero(label, money(abs(value)), tip = t("What the free amount is made of"), onClick = { session.open(Sheet.Free) }) {
        Said(line, align = TextAlign.Center)
        Row(Modifier.padding(top = 6.dp), Arrangement.spacedBy(14.dp)) {
            Term(free.balance, free.from?.let { t("in {account}", "account" to named(it)) } ?: t("in the account"))
            Minus()
            Term(free.owed, t("still to be debited"))
            if (free.aside > 0) {
                Minus()
                Term(free.aside, t("set aside"))
            }
        }
    }
}

@Composable
private fun Term(cents: Long, name: String) = Column(Modifier.semantics(mergeDescendants = true) {}, horizontalAlignment = Alignment.CenterHorizontally) {
    Figure(euros(cents), size = 16.sp, weight = GlimType.strong)
    Words(name, 13)
}

@Composable
private fun Minus() = BasicText("\u2212", Modifier.clearAndSetSemantics {}, glimType(16.sp, 0f, color = GlimTheme.colors.stoneTextSub))

/** Small words of a drawing. */
@Composable
internal fun Words(text: String, size: Int, modifier: Modifier = Modifier, strong: Boolean = false, color: Color = if (strong) GlimTheme.colors.stoneText else GlimTheme.colors.stoneTextSub) =
    BasicText(text, modifier, glimType(size.sp, GlimType.TRACKING_BODY, if (strong) GlimType.strong else GlimType.regular, color).copy(textAlign = TextAlign.Center, fontFeatureSettings = "tnum"))

/** A line that says what else there is about a card or a drawing. */
@Composable
internal fun Aside(text: String, modifier: Modifier = Modifier, align: TextAlign = TextAlign.Start) =
    BasicText(
        text,
        modifier.fillMaxWidth(),
        glimType(13.sp, GlimType.TRACKING_BODY, color = GlimTheme.colors.stoneTextMuted)
            .copy(lineHeight = 18.sp, textAlign = align, lineBreak = if (align == TextAlign.Center) LineBreak.Heading else LineBreak.Unspecified),
    )

/** The picture of what something expected belongs to. */
internal fun Books.artOf(b: Expected): String? {
    val (name, sub) = placeOf(b)
    val category = category(name)
    return category?.subs?.find { it.name == sub }?.art ?: category?.art
}
