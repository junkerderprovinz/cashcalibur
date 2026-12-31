package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.logic.BankLook
import cashcalibur.halleluja.design.logic.Books
import cashcalibur.halleluja.design.logic.accessTo
import cashcalibur.halleluja.design.logic.heldBy
import cashcalibur.halleluja.design.logic.worthText
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.BankMark
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.Picture
import cashcalibur.halleluja.design.ui.colourOf
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType

/** Whoever shares an account with me. */
@Composable
internal fun Holder(a: Account) {
    val said = App.books.heldBy(a) ?: return
    GlimText(said, Modifier.alpha(0.8f), GlimTextStep.Subline, maxLines = 1, overflow = TextOverflow.Ellipsis)
}

/** The name of an account as it is read out, with whoever shares it. */
internal fun Books.spoken(a: Account): String = listOfNotNull(named(a.name), heldBy(a)).joinToString(", ")

/** The mark of an account by itself, or its picture where it has none. */
@Composable
internal fun Emblem(a: Account, look: BankLook, size: Dp, picture: Dp, modifier: Modifier = Modifier) {
    val mark = look.mark
    if (App.phone.looks.isPictured(a)) Picture(App.phone.looks.artOf(a), modifier.requiredSize(picture))
    else if (mark != null) BankMark(look, mark, modifier.size(size))
    else GlimGlyph(Glyphs.bank, modifier, 22.dp, colourOf(look.ink))
}

/** The bank as it writes itself, or a mark beside a [name]. */
@Composable
private fun Letterhead(a: Account, look: BankLook, name: String, modifier: Modifier = Modifier) = Row(
    modifier.heightIn(min = 28.dp),
    Arrangement.spacedBy(GlimMetrics.space5),
    Alignment.CenterVertically,
) {
    val word = look.word
    if (word != null) {
        BankMark(look, word, Modifier.height(20.dp).semantics { contentDescription = name })
    } else {
        Emblem(a, look, 28.dp, 44.dp)
        BasicText(name, style = glimType(17.sp, GlimType.TRACKING_BODY, GlimType.strong, colourOf(look.ink)), maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun rememberOpen(a: Account): () -> Unit {
    val view = App.session.view
    return { view.go(Page.Account, a.id) }
}

@Composable
internal fun AccountCard(a: Account) {
    val books = App.books
    val look = App.phone.looks.lookOf(a)
    val isPictured = App.phone.looks.isPictured(a)
    val name = named(a.name)
    val byHand = a.bank == null
    val shape = glimOutline(GlimTheme.colors.shape.card)
    OnBank(look) {
        Box(Modifier.tap(onClick = rememberOpen(a)).then(if (a.archived) Modifier.faded(0.25f, 0.75f) else Modifier).fillMaxWidth().bankGround(look, shape, GlimTheme.lighting.raised).clip(shape)) {
            Ghost(a, look)
            Column(Modifier.fillMaxWidth().heightIn(min = 124.dp).padding(start = 20.dp, end = 20.dp, top = 18.dp, bottom = 16.dp), Arrangement.SpaceBetween) {
                Letterhead(a, look, if (isPictured) name else named(a.bank ?: a.name), Modifier.padding(bottom = 22.dp))
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(GlimMetrics.space6), Alignment.Bottom) {
                    Column(Modifier.weight(1f)) {
                        GlimText(
                            when {
                                !a.archived -> if (byHand) t("Kept by hand") else name
                                byHand -> t("Archived")
                                else -> t("{name}, archived", "name" to name)
                            },
                            weight = GlimType.medium,
                        )
                        Holder(a)
                        if (books.heldBy(a) == null && !byHand && !a.archived) AccessLine(a)
                    }
                    Figure(books.worthText(a), size = 24.sp, weight = GlimType.strong, tracking = -0.02f)
                }
            }
        }
    }
}

@Composable
private fun AccessLine(a: Account) = Row(Modifier.alpha(0.8f), Arrangement.spacedBy(5.dp), Alignment.CenterVertically) {
    GlimGlyph(if (a.connected) GlimGlyphs.sync else GlimGlyphs.pencil, size = 12.dp, color = GlimTheme.colors.stoneText)
    GlimText(accessTo(App.books.bankOf(a)), step = GlimTextStep.Subline)
}

/** The same account as one low line, for people with many of them. */
@Composable
internal fun AccountLine(a: Account) {
    val books = App.books
    val look = App.phone.looks.lookOf(a)
    val worth = books.worthText(a)
    val spoken = "${books.spoken(a)}, ${a.bank?.let(::named) ?: t("kept by hand")}, $worth"
    OnBank(look) {
        Row(
            Modifier
                .tap(name = spoken, onClick = rememberOpen(a))
                .then(if (a.archived) Modifier.faded(0.25f, 0.75f) else Modifier)
                .fillMaxWidth()
                .heightIn(min = 52.dp)
                .bankGround(look, glimOutline(GlimTheme.colors.shape.control), GlimTheme.lighting.raised)
                .padding(horizontal = 16.dp, vertical = 6.dp)
                .clearAndSetSemantics {},
            Arrangement.spacedBy(GlimMetrics.space6),
            Alignment.CenterVertically,
        ) {
            Box(Modifier.size(32.dp), contentAlignment = Alignment.Center) { Emblem(a, look, 26.dp, 38.dp) }
            Column(Modifier.weight(1f)) {
                GlimText(named(a.name), weight = GlimType.medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Holder(a)
            }
            Figure(worth, size = 16.sp, weight = GlimType.strong)
        }
    }
}

/** The head of the page of an account, in the colours of its bank. */
@Composable
internal fun AccountHead(a: Account, content: @Composable ColumnScope.() -> Unit) {
    val look = App.phone.looks.lookOf(a)
    val shape = glimOutline(GlimTheme.colors.shape.card)
    OnBank(look) {
        Box((if (a.archived) Modifier.faded(0.25f, 1f) else Modifier).fillMaxWidth().bankGround(look, shape, GlimTheme.lighting.raised).clip(shape)) {
            Ghost(a, look)
            Column(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 18.dp), Arrangement.spacedBy(4.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Letterhead(a, if (a.bank == null) look.copy(word = null) else look, a.bank?.let(::named) ?: t("Kept by hand"), Modifier.weight(1f))
                    if (a.archived) Laid(look)
                }
                content()
            }
        }
    }
}

@Composable
private fun Laid(look: BankLook) = GlimText(
    t("Archived"),
    Modifier.glimSurface(colourOf(look.ink).copy(alpha = 0.16f), glimOutline(GlimTheme.colors.shape.pill)).padding(horizontal = 8.dp, vertical = 3.dp),
    GlimTextStep.Meta,
    GlimType.medium,
)
