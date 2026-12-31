package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.logic.BankLook
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.worthText
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.colourOf
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.words.named
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.LocalGlimColors
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface

/** An account to switch on or off, small enough that several fit side by side. */
@Composable
fun AccountChip(a: Account, on: Boolean, onClick: () -> Unit) {
    val look = App.phone.looks.lookOf(a)
    val spoken = "${App.books.spoken(a)}, ${App.books.worthText(a)}"
    val press = Modifier.tap(name = spoken, onClick = onClick).semantics { selected = on }
    if (on) {
        OnBank(look) { Pocket(a, look, press.then(if (a.archived) Modifier.faded(0.25f, 0.75f) else Modifier), ::euros) { Check(true, colourOf(look.ink), colourOf(look.ground)) } }
    } else {
        val c = GlimTheme.colors
        CompositionLocalProvider(LocalGlimColors provides c.copy(stoneText = c.stoneTextSub)) {
            Pocket(a, null, press, ::euros) { Check(false, c.stoneTextSub, c.stoneSurface3) }
        }
    }
}

/** An account that leads to its page, small enough that several fit side by side. */
@Composable
fun AccountPocket(a: Account) {
    val view = App.session.view
    val look = App.phone.looks.lookOf(a)
    val spoken = "${App.books.spoken(a)}, ${App.books.worthText(a)}"
    OnBank(look) { Pocket(a, look, Modifier.tap(name = spoken) { view.go(Page.Account, a.id) }, ::money) }
}

/** An account on the ground of its bank, or on that of the page without its [look]. */
@Composable
private fun Pocket(a: Account, look: BankLook?, modifier: Modifier, format: (Long) -> String, end: @Composable () -> Unit = {}) {
    val c = GlimTheme.colors
    val shape = glimOutline(c.shape.card)
    val ground = if (look == null) Modifier.glimSurface(c.stoneSurface3, shape) else Modifier.bankGround(look, shape, GlimTheme.lighting.raised)
    val own = App.phone.looks.lookOf(a)
    Column(modifier.width(138.dp).fillMaxHeight().heightIn(min = 96.dp).then(ground).padding(12.dp).clearAndSetSemantics {}) {
        Row(Modifier.fillMaxWidth().height(28.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            Box(contentAlignment = Alignment.CenterStart) {
                Emblem(a, if (look == null) own.copy(ink = GREY) else own, 24.dp, 38.dp, if (look == null) Modifier.faded(0f, 0.7f) else Modifier)
            }
            end()
        }
        Spacer(Modifier.weight(1f))
        GlimText(named(a.name), Modifier.padding(top = 8.dp), weight = GlimType.medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Holder(a)
        Figure(App.books.worthText(a, format), size = 16.sp, weight = GlimType.strong)
    }
}

/** The ink of a mark that is switched off, which is read on the light and on the dark stone. */
private const val GREY = "#808080"

@Composable
private fun Check(on: Boolean, ink: Color, ground: Color) = Box(
    Modifier.size(20.dp).then(if (on) Modifier.background(ink, CircleShape) else Modifier.border(2.dp, ink, CircleShape)),
    contentAlignment = Alignment.Center,
) { if (on) GlimGlyph(GlimGlyphs.check, size = 12.dp, color = ground) }
