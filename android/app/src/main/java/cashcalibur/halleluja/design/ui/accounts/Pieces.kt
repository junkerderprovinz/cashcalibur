package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Blank
import cashcalibur.halleluja.design.ui.Tile
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.accentInk
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface

/** The sign over a [Blank]. */
@Composable
fun Sign(glyph: GlimGlyphData) {
    val c = GlimTheme.colors
    Box(Modifier.size(56.dp).glimSurface(c.accentSoft, glimOutline(c.shape.control)), contentAlignment = Alignment.Center) { GlimGlyph(glyph, size = 28.dp, color = c.accentInk) }
}

@Composable
fun AskingBank() = Blank(t("Asking the bank"), picture = { Sign(GlimGlyphs.sync) })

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
