package cashcalibur.halleluja.design.ui.settings

import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.core.net.toUri
import cashcalibur.halleluja.design.data.KeptBackups
import cashcalibur.halleluja.design.data.Restored
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.keptBackups
import cashcalibur.halleluja.design.data.restore
import cashcalibur.halleluja.design.data.restoreFile
import cashcalibur.halleluja.design.logic.FOLDER_TROUBLE
import cashcalibur.halleluja.design.logic.clock
import cashcalibur.halleluja.design.logic.fileSize
import cashcalibur.halleluja.design.logic.relativeDay
import cashcalibur.halleluja.design.logic.restoredLine
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Nothing
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SaveFoot
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.Typing
import cashcalibur.halleluja.design.ui.pickedFrom
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberFilePick
import cashcalibur.halleluja.design.words.sentence
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import java.time.ZoneId
import kotlinx.coroutines.delay

/** How long a second tap counts as the answer to the question of the first. */
private const val SURE_MS = 4000L

/** Says what a restore came to and closes its window. */
private fun Session.sayRestored(done: Restored) {
    close()
    say(restoredLine(done))
}

/** The backups on the server and the way to one on this phone. */
@Composable
fun BackupsWindow() {
    val session = App.session
    val busy = rememberBusy()
    var kept: KeptBackups? by remember { mutableStateOf(null) }
    var refused: String? by remember { mutableStateOf(null) }
    var chosen: String? by remember { mutableStateOf(null) }
    var asked: String? by remember { mutableStateOf(null) }
    LaunchedEffect(Unit) {
        kept = session.attempt({
            refused = it.code
            null
        }) { session.keptBackups() }
    }
    LaunchedEffect(asked) {
        delay(SURE_MS)
        asked = null
    }
    fun take(from: String, isFile: Boolean, restore: suspend () -> Restored?) {
        session.run {
            busy.run {
                chosen = from
                val done = session.attempt {
                    try {
                        restore()
                    } catch (e: Refused) {
                        if (e.code != "backup_locked") throw e
                        session.open(Sheet.Unlock(from, isFile))
                        null
                    }
                }
                chosen = null
                if (done != null) session.sayRestored(done)
            }
        }
    }
    val pick = rememberFilePick("*/*") { file -> take(file.uri.toString(), true) { session.restoreFile(file.name, file.body, file.mark, null) } }
    val list = kept?.list.orEmpty()
    val byFile = chosen != null && list.none { it.name == chosen }
    val sure = t("Really replace everything?")
    SheetFrame(
        t("Import a backup"),
        foot = {
            Btn(t("Cancel"), GlimGlyphs.close) { session.close() }
            Btn(if (byFile) t("Restoring") else t("Choose a file"), if (byFile) GlimGlyphs.sync else GlimGlyphs.upload, ask = sure, enabled = !busy.on, onClick = pick)
        },
    ) {
        val trouble = refused ?: kept?.trouble?.takeIf { it in FOLDER_TROUBLE }
        if (kept == null && refused == null) {
            Typing()
        } else if (list.isEmpty()) {
            Nothing(if (trouble == null) t("There's no backup on the server yet.") else sentence(trouble))
        } else {
            Rows {
                for (backup in list) {
                    val asks = asked == backup.name
                    ListRow(
                        relativeDay(backup.made.atZone(ZoneId.systemDefault()).toLocalDate().toString()),
                        sub = if (chosen == backup.name) t("Restoring") else if (asks) sure else t("{time}", "time" to clock(backup.made)),
                        value = fileSize(backup.size),
                        ask = asks,
                        plain = true,
                    ) {
                        if (busy.on) return@ListRow
                        asked = if (asks) null else backup.name
                        if (asks) take(backup.name, false) { session.restore(backup.name, null) }
                    }
                }
            }
        }
    }
}

@Composable
fun UnlockWindow(from: String, isFile: Boolean) {
    val session = App.session
    val files = LocalContext.current.contentResolver
    val busy = rememberBusy()
    var password by remember { mutableStateOf("") }
    var wrong by remember { mutableStateOf(false) }
    val go = {
        session.run {
            busy.run {
                val done = session.attempt {
                    try {
                        if (isFile) pickedFrom(files, from.toUri()).let { session.restoreFile(it.name, it.body, it.mark, password) } else session.restore(from, password)
                    } catch (e: Refused) {
                        if (e.code != "wrong_password") throw e
                        wrong = true
                        null
                    }
                }
                if (done != null) session.sayRestored(done)
            }
        }
        Unit
    }
    SheetFrame(t("Password of the backup"), foot = { SaveFoot(t("Import"), GlimGlyphs.importGlyph, password.isNotEmpty(), busy.on, go) }) {
        Said(t("This backup is encrypted. It opens with the password you had back then."))
        Field(t("Password"), password, { password = it; wrong = false }, typed = Typed.Password, focus = true, onDone = { if (password.isNotEmpty() && !busy.on) go() })
        if (wrong) Note(t("The password doesn't match this backup."), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, GlimNoticeTone.Warn)
    }
}
