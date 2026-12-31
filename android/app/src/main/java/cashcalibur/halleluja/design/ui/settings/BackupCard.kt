package cashcalibur.halleluja.design.ui.settings

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.BackupSettings
import cashcalibur.halleluja.design.data.KeptBackups
import cashcalibur.halleluja.design.data.Plan
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.keptBackups
import cashcalibur.halleluja.design.logic.FOLDER_TROUBLE
import cashcalibur.halleluja.design.logic.Free
import cashcalibur.halleluja.design.logic.Slot
import cashcalibur.halleluja.design.logic.backupFailures
import cashcalibur.halleluja.design.logic.backupLine
import cashcalibur.halleluja.design.logic.backupSlots
import cashcalibur.halleluja.design.logic.two
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.Named
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.copy
import cashcalibur.halleluja.design.ui.rememberAutosave
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberDownload
import cashcalibur.halleluja.design.words.sentence
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimSwitch
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimTimePicker
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.GlimUnitField
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.nested
import java.time.LocalTime
import kotlinx.serialization.encodeToString

/** The plan the server backs itself up by, which saves itself, and the ways to take a copy along. */
@Composable
internal fun BackupCard(settings: BackupSettings, place: Int) {
    val session = App.session
    val books = App.books
    var kept: KeptBackups? by remember { mutableStateOf(null) }
    var refused: String? by remember { mutableStateOf(null) }
    var made by remember { mutableIntStateOf(0) }
    LaunchedEffect(books.data.rev, made) {
        session.attempt({ null }) { session.keptBackups() }?.let { kept = it }
    }
    val draft = rememberAutosave { text ->
        session.attempt {
            try {
                session.act(command("backups", "patch" to jsonOf(mapOf("plan" to WIRE.parseToJsonElement(text)))))
                refused = null
                true
            } catch (e: Refused) {
                if (e.code !in FOLDER_TROUBLE) throw e
                refused = e.code
                false
            }
        } == true
    }
    val shown = draft.text(WIRE.encodeToString(settings.plan))
    val plan = remember(shown) { WIRE.decodeFromString<Plan>(shown) }
    val change = { next: Plan -> draft.type(WIRE.encodeToString(next)) }
    val hint = t("CashCalibur keeps copies of its settings for you on a schedule. A new copy is only made when something has changed, and the oldest one goes once there are more than you keep.")
    Card(t("Automatic backups"), hint, place) {
        Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space6)) {
            State(plan, kept, change)
            for (failure in kept?.let(books::backupFailures).orEmpty()) Wrong(failure)
            if (plan.on) Schedule(plan, change)
            Folder(plan, refused ?: kept?.trouble?.takeIf { it in FOLDER_TROUBLE }, change)
            Protection(settings.carry)
            Copies { made++ }
        }
    }
}

@Composable
private fun Well(content: @Composable ColumnScope.() -> Unit) =
    Column(Modifier.fillMaxWidth().glimSurface(GlimTheme.colors.stoneSurface2, glimOutline(GlimTheme.colors.shape.nested)).padding(GlimMetrics.space8), Arrangement.spacedBy(GlimMetrics.space5), content = content)

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun State(plan: Plan, kept: KeptBackups?, onChange: (Plan) -> Unit) = Well {
    val c = GlimTheme.colors
    val name = t("Back up automatically")
    Row(
        Modifier.fillMaxWidth().toggleable(plan.on, remember { MutableInteractionSource() }, indication = null, role = Role.Switch) { onChange(plan.copy(on = it)) }.semantics { contentDescription = name },
        Arrangement.spacedBy(GlimMetrics.space6),
        Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f), Arrangement.spacedBy(GlimMetrics.space1)) {
            GlimText(if (plan.on) t("Backs up automatically") else t("Automatic backups are off"), step = GlimTextStep.Title, weight = GlimType.strong)
            if (kept != null) GlimText(backupLine(plan, kept.list.firstOrNull()), step = GlimTextStep.Subline, color = c.stoneTextSub)
        }
        GlimSwitch(name, plan.on, { onChange(plan.copy(on = it)) }, Modifier.clearAndSetSemantics {}, hideLabel = true)
    }
    if (kept == null) return@Well
    FlowRow(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) { for (slot in backupSlots(kept.list.size, plan)) Mark(slot) }
    GlimText(t("{count} of {keep} kept", "count" to minOf(kept.list.size, plan.keep), "keep" to plan.keep), step = GlimTextStep.Subline, color = c.stoneTextSub)
}

@Composable
private fun Mark(slot: Slot) {
    val c = GlimTheme.colors
    val shape = glimOutline(3f)
    val box = Modifier.size(10.dp, 22.dp)
    when (slot) {
        Slot.Kept -> Box(box.glimSurface(c.accent, shape))
        Slot.Free -> Box(box.glimSurface(c.stoneText.copy(alpha = 0.14f), shape))
        Slot.Next -> Box(
            box.drawBehind {
                val line = 2.dp.toPx()
                drawRoundRect(
                    c.accent, Offset(line / 2, line / 2), Size(size.width - line, size.height - line), CornerRadius(2.dp.toPx()),
                    Stroke(line, pathEffect = PathEffect.dashPathEffect(floatArrayOf(3.dp.toPx(), 2.dp.toPx()))),
                )
            },
        )
    }
}

@Composable
private fun Schedule(plan: Plan, onChange: (Plan) -> Unit) = Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) {
    Setting(t("Interval")) {
        GlimUnitField(plan.everyDays, { onChange(plan.copy(everyDays = it)) }, if (plan.everyDays == 1) t("day") else t("days"), Modifier.width(160.dp), t("Days between backups"), min = 1, max = 365)
    }
    Setting(t("At|a time of day")) {
        val time = LocalTime.parse(plan.at)
        GlimTimePicker(time.hour * 60 + time.minute, { onChange(plan.copy(at = "${two(it / 60)}:${two(it % 60)}")) }, label = t("Time of day"))
    }
    Setting(t("Keep|backups")) {
        GlimUnitField(plan.keep, { onChange(plan.copy(keep = it)) }, "", Modifier.width(160.dp), t("Backups to keep"), min = 1, max = 1000)
    }
}

@Composable
private fun Setting(name: String, field: @Composable () -> Unit) = Row(
    Modifier.fillMaxWidth().glimSurface(GlimTheme.colors.stoneSurface2, glimOutline(GlimTheme.colors.shape.nested)).padding(GlimMetrics.space6),
    Arrangement.SpaceBetween,
    Alignment.CenterVertically,
) {
    GlimText(name, step = GlimTextStep.Subline)
    field()
}

@Composable
private fun Folder(plan: Plan, trouble: String?, onChange: (Plan) -> Unit) = Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space3)) {
    Named(t("Folder"), t("Leave it empty and CashCalibur keeps the copies next to its settings. Each copy holds what an export holds, so pick a place only you can open."))
    Field(t("Backup folder"), plan.folder, { onChange(plan.copy(folder = it)) }, hint = "/config/backups", typed = Typed.Address, onDone = {})
    if (trouble != null) Wrong(sentence(trouble))
}

/** Whether the backups are locked, and whether keys and the access to banks go along. */
@Composable
private fun Protection(carry: Boolean) {
    val session = App.session
    val locked = App.books.data.locked
    if (locked) {
        Guard(t("Protected by a password"), if (carry) t("Stored credentials go in encrypted.") else t("Credentials stay out."), safe = true)
    } else {
        Guard(t("No password"), t("Set a password under {place} to back up credentials too.", "place" to t("Settings > Lock")), safe = false)
    }
    SwitchRow(t("Include credentials"), carry && locked, enabled = locked) { session.run { session.tell(command("backups", "patch" to jsonOf(mapOf("carry" to it)))) } }
}

@Composable
private fun Copies(onMade: () -> Unit) {
    val session = App.session
    val busy = rememberBusy()
    val download = rememberDownload()
    Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) {
        Btn(t("Export"), GlimGlyphs.exportGlyph, wide = true, enabled = !busy.on) {
            session.run {
                busy.run { download("backup", "POST") }
                onMade()
            }
        }
        Btn(t("Import"), GlimGlyphs.importGlyph, wide = true, enabled = !busy.on) { session.open(Sheet.Backups) }
        Btn(t("Save as a spreadsheet"), GlimGlyphs.fileSheet, wide = true, enabled = !busy.on) { session.run { busy.run { download("export.csv", "GET") } } }
    }
}
