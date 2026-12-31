package cashcalibur.halleluja.design.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimBadge
import io.github.junkerderprovinz.glimstone.GlimBadgeSize
import io.github.junkerderprovinz.glimstone.GlimBadgeTone
import io.github.junkerderprovinz.glimstone.GlimButton
import io.github.junkerderprovinz.glimstone.GlimConfirmButton
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimLabelMode
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimTone
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType

/** What a button shows of its last run: that it is under way, and then how it went. */
class Trial {
    var busy by mutableStateOf(false)
        private set
    var good: Boolean? by mutableStateOf(null)
        private set

    suspend fun run(work: suspend () -> Boolean) {
        busy = true
        good = null
        try {
            good = work()
        } finally {
            busy = false
        }
    }
}

@Composable
fun rememberTrial(): Trial = remember { Trial() }

/** How a connection stands. */
enum class Health(internal val tone: GlimBadgeTone) {
    Connected(GlimBadgeTone.Ok),
    Soon(GlimBadgeTone.Warn),
    Cut(GlimBadgeTone.Fail),
    ;

    internal val label: String
        get() = when (this) {
            Connected -> t("Connected")
            Soon -> t("Expires soon")
            Cut -> t("Disconnected")
        }
}

/**
 * A bank or a service this server is connected to. Its [mark] stands on a tile of the colour [ground], and [state] is
 * said in the words of [health] unless there are better ones. The first button is the one that tries it out.
 */
@Composable
fun ConnectionRow(
    name: String,
    status: String,
    trial: Trial,
    tryLabel: String,
    tryGlyph: GlimGlyphData,
    onTry: () -> Unit,
    editLabel: String,
    onEdit: () -> Unit,
    onRemove: () -> Unit,
    modifier: Modifier = Modifier,
    health: Health = Health.Connected,
    state: String = health.label,
    ground: Color = GlimTheme.colors.accent,
    mark: @Composable () -> Unit,
) {
    val c = GlimTheme.colors
    val shape = glimOutline(c.shape.card)
    Row(modifier.fillMaxWidth().height(IntrinsicSize.Min).heightIn(min = 112.dp).clip(shape).glimSurface(c.stoneSurface2, shape)) {
        Box(Modifier.width(72.dp).fillMaxHeight().glimSurface(ground, glimOutline(0f)), contentAlignment = Alignment.Center) { mark() }
        Column(Modifier.weight(1f).padding(GlimMetrics.space6), Arrangement.spacedBy(GlimMetrics.space3, Alignment.CenterVertically)) {
            Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space4), verticalAlignment = Alignment.CenterVertically) {
                BasicText(name, Modifier.weight(1f).semantics { heading() }, glimType(15.sp, GlimType.TRACKING_BODY, GlimType.strong, c.stoneText), maxLines = 1, overflow = TextOverflow.Ellipsis)
                GlimBadge(state, tone = health.tone, size = GlimBadgeSize.Large)
            }
            GlimText(status, step = GlimTextStep.Subline, color = c.stoneTextSub)
            Row(Modifier.align(Alignment.End), Arrangement.spacedBy(GlimMetrics.space3)) {
                val tone = if (trial.busy || trial.good == null) GlimTone.Neutral else if (trial.good == true) GlimTone.Ok else GlimTone.Danger
                val glyph = if (tone == GlimTone.Ok) GlimGlyphs.check else if (tone == GlimTone.Danger) GlimGlyphs.close else tryGlyph
                GlimButton(tryLabel, onTry, glyph = glyph, tone = tone, mode = GlimLabelMode.Glyph, busy = trial.busy, busyLabel = tryLabel)
                GlimButton(editLabel, onEdit, glyph = GlimGlyphs.pencil, mode = GlimLabelMode.Glyph)
                GlimConfirmButton(t("Disconnect"), onRemove, glyph = GlimGlyphs.trash, question = t("Really disconnect?"), mode = GlimLabelMode.Glyph)
            }
        }
    }
}
