package cashcalibur.halleluja.design.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Autosave
import cashcalibur.halleluja.design.logic.Span
import cashcalibur.halleluja.design.logic.allWords
import cashcalibur.halleluja.design.logic.periodOf
import cashcalibur.halleluja.design.logic.spanOf
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.GlimUnitChoice
import io.github.junkerderprovinz.glimstone.GlimUnitField
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import kotlinx.coroutines.delay

/** The keywords somebody has entered, each with a way to drop it, and the field for the next one. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Keywords(words: List<String>, text: String, hint: String, onWords: (List<String>) -> Unit, onText: (String) -> Unit, below: @Composable () -> Unit = {}) =
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(GlimMetrics.space3)) {
        fun add() {
            onWords(allWords(words, text))
            onText("")
        }
        if (words.isNotEmpty()) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space4), verticalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) {
                for (word in words) DropChip(word, t("Remove the keyword {word}", "word" to word)) { onWords(words - word) }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space4), verticalAlignment = Alignment.CenterVertically) {
            Field(t("Keyword"), text, onText, Modifier.weight(1f), hint = if (words.isEmpty()) hint else t("Another keyword"), onDone = ::add)
            IconBtn(t("Add a keyword"), GlimGlyphs.add, size = 18.dp, enabled = text.isNotBlank(), boxed = true, onClick = ::add)
        }
        below()
    }

/** Something that was picked or typed, to take away again. Its [name] says so where nobody sees the cross. */
@Composable
fun DropChip(text: String, name: String, onDrop: () -> Unit) {
    val c = GlimTheme.colors
    Row(
        Modifier
            .heightIn(min = 40.dp)
            .tap(name = name, onClick = onDrop)
            .glimSurface(c.stoneSurface2, glimOutline(c.shape.pill))
            .padding(horizontal = 14.dp),
        Arrangement.spacedBy(GlimMetrics.space3),
        Alignment.CenterVertically,
    ) {
        GlimText(text, weight = GlimType.medium)
        GlimGlyph(GlimGlyphs.close, size = 12.dp, color = c.stoneTextSub)
    }
}

@Composable
private fun nameOf(span: Span) = when (span) {
    Span.Days -> t("Days")
    Span.Weeks -> t("Weeks")
    Span.Months -> t("Months")
}

private const val PAUSE = 600L

/**
 * The usual periods, and one more entry for a number of the person's own. A period is written as in "6w". With [later]
 * a typed number counts after a pause, for a window that saves by itself.
 */
@Composable
fun PeriodPick(
    label: String,
    list: List<Pair<String, String>>,
    value: String,
    units: List<Span>,
    modifier: Modifier = Modifier,
    glyph: GlimGlyphData = GlimGlyphs.calendar,
    later: Boolean = false,
    onChange: (period: String, own: Boolean) -> Unit,
) = Column(modifier.fillMaxWidth(), Arrangement.spacedBy(GlimMetrics.space4)) {
    var own by rememberSaveable { mutableStateOf(list.none { it.first == value }) }
    var waiting: String? by remember { mutableStateOf(null) }
    val send by rememberUpdatedState {
        waiting?.let { onChange(it, true) }
        waiting = null
    }
    if (later) {
        LaunchedEffect(waiting) {
            if (waiting == null) return@LaunchedEffect
            delay(PAUSE)
            send()
        }
        DisposableEffect(Unit) { onDispose { send() } }
    }
    val shown = waiting ?: value
    val span = spanOf(shown, units)
    val number = shown.takeWhile(Char::isDigit).toIntOrNull()?.takeIf { it > 0 } ?: 1
    Select(label, list.map { (period, name) -> Option<String?>(period, name, glyph) } + Option(null, t("Your own choice"), GlimGlyphs.pencil), value.takeUnless { own }) {
        own = it == null
        waiting = null
        onChange(it ?: periodOf(number, span), it == null)
    }
    if (own) {
        val type = { n: Int -> if (later) waiting = periodOf(n, span) else onChange(periodOf(n, span), true) }
        val name = t("{name}, number", "name" to label)
        if (units.size == 1) {
            GlimUnitField(number, type, nameOf(span), Modifier.fillMaxWidth(), name, min = 1, max = span.most)
        } else {
            GlimUnitField(
                number, type, span,
                {
                    waiting = null
                    onChange(periodOf(number, it), true)
                },
                units.map { GlimUnitChoice(it, nameOf(it)) }, t("{name}, unit", "name" to label), Modifier.fillMaxWidth(), name, min = 1, max = span.most,
            )
        }
    }
}

/** A field that saves itself with [save], also when its window closes over it. */
@Composable
fun rememberAutosave(vararg keys: Any?, save: suspend (String) -> Boolean): Autosave {
    val session = App.session
    val field = remember(session, *keys) { Autosave(session::run, save) }
    DisposableEffect(field) { onDispose { field.flush() } }
    return field
}

/** Tells a button to rest while its work is under way. */
class Busy {
    var on by mutableStateOf(false)
        private set

    suspend fun <T> run(work: suspend () -> T): T {
        on = true
        try {
            return work()
        } finally {
            on = false
        }
    }
}

@Composable
fun rememberBusy(): Busy = remember { Busy() }
