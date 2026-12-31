package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Tile
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.accentInk
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType

/** Says one thing in the middle of a page or a window that has nothing else to show. */
@Composable
fun Blank(title: String, modifier: Modifier = Modifier, sign: @Composable () -> Unit, more: @Composable ColumnScope.() -> Unit = {}) = Box(modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
    Column(
        Modifier.widthIn(max = 320.dp).padding(horizontal = 12.dp, vertical = 24.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        sign()
        BasicText(title, Modifier.semantics { heading() }, glimType(20.sp, GlimType.TRACKING_TITLE, GlimType.strong, GlimTheme.colors.stoneText).copy(lineHeight = 26.sp, textAlign = TextAlign.Center))
        more()
    }
}

/** The sign over a [Blank]. */
@Composable
fun Sign(glyph: GlimGlyphData) {
    val c = GlimTheme.colors
    Box(Modifier.size(56.dp).glimSurface(c.accentSoft, glimOutline(c.shape.control)), contentAlignment = Alignment.Center) { GlimGlyph(glyph, size = 28.dp, color = c.accentInk) }
}

@Composable
fun AskingBank() = Blank(t("Asking the bank"), sign = { Sign(GlimGlyphs.sync) })

/** A remark in small letters. */
@Composable
fun Remark(text: String) = GlimText(text, step = GlimTextStep.Subline, color = GlimTheme.colors.stoneTextMuted)

@Composable
fun NewTile() = Tile(GlimGlyphs.add)

/** What a window is about. Once that is gone the window closes, and shows the last of it on its way down. */
@Composable
fun <T : Any> lasting(now: T?): T? {
    val session = App.session
    val last = remember { Last<T>() }
    if (now != null) last.thing = now
    LaunchedEffect(now == null) { if (now == null) session.close() }
    return last.thing
}

private class Last<T> {
    var thing: T? = null
}
