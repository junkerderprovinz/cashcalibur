package cashcalibur.halleluja.design.ui

import android.os.SystemClock
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType

/** A screen that asks or says one thing, with its buttons at the foot. With a [list] the [body] stands still over it. */
@Composable
fun Screen(title: String, hint: String? = null, glyph: GlimGlyphData? = null, logo: Boolean = false, foot: @Composable ColumnScope.() -> Unit = {}, list: (LazyListScope.() -> Unit)? = null, body: @Composable ColumnScope.() -> Unit = {}) = key(title) {
    val born = remember { SystemClock.uptimeMillis() }
    CompositionLocalProvider(LocalBorn provides born) {
        Box(Modifier.fillMaxSize().safeDrawingPadding(), contentAlignment = Alignment.TopCenter) {
            Column(Modifier.widthIn(max = 432.dp).fillMaxHeight().padding(horizontal = 16.dp, vertical = 8.dp)) {
                Column(
                    Modifier.weight(1f).fillMaxWidth().then(if (list == null) Modifier.verticalScroll(rememberScrollState()) else Modifier).padding(vertical = 16.dp).arrive(0),
                    verticalArrangement = Arrangement.spacedBy(18.dp, Alignment.CenterVertically),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    val c = GlimTheme.colors
                    if (logo) Logo(104.dp)
                    if (glyph != null) {
                        Box(Modifier.size(72.dp).glimSurface(c.accent, glimOutline(c.shape.card), GlimTheme.lighting.accent, GlimTheme.lighting.sheen), contentAlignment = Alignment.Center) {
                            GlimGlyph(glyph, size = 36.dp, color = c.accentContrast)
                        }
                    }
                    BasicText(title, Modifier.semantics { heading() }, glimType(28.sp, -0.02f, GlimType.strong, c.stoneText).copy(lineHeight = 34.sp, textAlign = TextAlign.Center))
                    if (hint != null) Hint(hint)
                    body()
                    if (list != null) LazyColumn(Modifier.weight(1f).fillMaxWidth(), content = list)
                }
                Column(Modifier.fillMaxWidth().padding(vertical = 8.dp).arrive(1), verticalArrangement = Arrangement.spacedBy(8.dp), content = foot)
            }
        }
    }
}
