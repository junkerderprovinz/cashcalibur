package cashcalibur.halleluja.design.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Encryption
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.guardOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Busy
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.Named
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.copy
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberSave
import cashcalibur.halleluja.design.words.signInSentence
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimButtonRow
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.accentGlyphLit
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType
import io.github.junkerderprovinz.glimstone.nested

@Composable
internal fun EncryptionCard(state: Encryption, place: Int) {
    val session = App.session
    val busy = rememberBusy()
    val hint = t("While a password is set, CashCalibur encrypts everything it keeps. Nobody else can read a copy of the folder, and on a new machine CashCalibur asks once for the password or a recovery code.")
    Card(t("Encryption"), hint, place) {
        Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space6)) {
            val guard = guardOf(state, App.books.data.locked)
            Guard(guard.title, guard.line, guard.safe)
            if (state.sealed) {
                val make = { makeCodes(session, busy) }
                Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space5)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space6), verticalAlignment = Alignment.CenterVertically) {
                        Named(t("Recovery codes"), t("Each code works once. Use one if you've forgotten your password, if the phone with your authenticator app is missing or if you want to open your data on another server."), Modifier.weight(1f))
                        GlimText(if (state.codes == 0) t("None yet") else t("Unused: {count}", "count" to state.codes), weight = GlimType.medium)
                    }
                    GlimButtonRow(Modifier.padding(top = GlimMetrics.space3)) {
                        if (state.codes == 0) Btn(t("Create codes"), GlimGlyphs.add, busy = busy.on, onClick = make) else Btn(t("Make new ones"), GlimGlyphs.refresh, ask = t("Really overwrite?"), busy = busy.on, onClick = make)
                    }
                }
            }
        }
    }
}

/** Makes the codes that open the data and shows them. */
private fun makeCodes(session: Session, busy: Busy) {
    session.run { busy.run { session.attempt(::signInSentence) { session.access.newKeyCodes() }?.let { session.open(Sheet.RecoveryCodes(it)) } } }
}

/** A band that says what protects the data, or in the colour of a warning that nothing does. */
@Composable
internal fun Guard(title: String, line: String, safe: Boolean) {
    val c = GlimTheme.colors
    val tint = if (safe) c.accent else c.statusWarnSolid
    Row(
        Modifier.fillMaxWidth().glimSurface(tint.copy(alpha = 0.12f).compositeOver(c.stoneSurface2), glimOutline(c.shape.nested)).padding(GlimMetrics.space8),
        Arrangement.spacedBy(GlimMetrics.space8),
        Alignment.CenterVertically,
    ) {
        GlimGlyph(GlimGlyphs.tabSecurity, size = 24.dp, color = if (safe) c.accentGlyphLit else tint)
        Column(Modifier.weight(1f), Arrangement.spacedBy(GlimMetrics.space1)) {
            GlimText(title, weight = GlimType.strong)
            GlimText(line, step = GlimTextStep.Subline, color = c.stoneTextSub)
        }
    }
}

/**
 * Offers new codes, and after a new password a new key as well. With [renewed] there is one already, so it makes the
 * codes by itself. It stays open after a failure, since the answer may be lost and the old codes with it.
 */
@Composable
fun CodesWindow(had: Boolean, renewable: Boolean, renewed: Boolean) {
    val session = App.session
    val access = session.access
    val busy = rememberBusy()
    var known by rememberSaveable { mutableStateOf(false) }
    DisposableEffect(Unit) { onDispose(access::forgetChanged) }
    LaunchedEffect(Unit) { if (renewed) makeCodes(session, busy) }
    val renew = {
        val changed = access.changed
        if (changed != null) {
            session.run {
                busy.run {
                    when (session.attempt(::signInSentence) { access.renew(changed) }) {
                        true -> session.open(Sheet.Codes(had = false, renewed = true))
                        false -> session.say(t("The encryption didn't work. All your data is still there, and the previous key stays valid."))
                        null -> Unit
                    }
                }
            }
        }
    }
    SheetFrame(
        t("Recovery codes"),
        foot = {
            Btn(t("Later"), GlimGlyphs.close, enabled = !busy.on) { session.close() }
            if (known) {
                Btn(t("Encrypt again"), GlimGlyphs.key, main = true, busy = busy.on, onClick = renew)
            } else {
                Btn(if (had) t("Create new codes") else t("Create codes"), GlimGlyphs.add, main = true, busy = busy.on) { makeCodes(session, busy) }
            }
        },
    ) {
        Said(
            when {
                known -> t("CashCalibur makes a backup first and then encrypts everything with a new key. The app is closed until that's done, usually for only a few minutes. After that you get five new codes, and the old ones no longer work. Backups you keep elsewhere still open with the old password.")
                renewed -> t("Everything is encrypted again. Your old codes no longer work, so here are five new ones.")
                had -> t("Your old recovery codes stay valid until you create new ones. If nobody else knows them, you can keep them.")
                else -> t("You have no recovery codes right now. One of them gets you to your data even if you forget the password or your phone is missing.")
            },
        )
        if (renewable) SwitchRow(t("Someone may know my old password"), known, enabled = !busy.on) { known = it }
    }
}

/** Shows codes the one time they can be seen. */
@Composable
fun RecoveryCodesWindow(codes: List<String>, signIn: Boolean, said: String?) {
    val session = App.session
    val context = LocalContext.current
    val save = rememberSave()
    val copied = t("Copied.")
    val done = {
        session.close()
        if (said != null) session.say(said)
    }
    SheetFrame(
        t("Recovery codes"),
        foot = {
            Btn(t("Copy all"), GlimGlyphs.copy) { context.copy(session, codes.joinToString("\n"), copied, secret = true) }
            Btn(t("Download"), GlimGlyphs.download) { save("cashcalibur-codes.txt", "text/plain") { it.write(codes.joinToString("\n", postfix = "\n").encodeToByteArray()) } }
            Btn(t("I've saved them"), GlimGlyphs.check, main = true, onClick = done)
        },
    ) {
        Said(
            if (signIn) {
                t("If your phone is ever missing, each of these codes signs you in once. You only see them now, so keep them somewhere safe, in your password manager for example.")
            } else {
                t("Each code works once, in place of a forgotten password or a missing phone. You only see them now, so keep them somewhere safe, in your password manager for example.")
            },
        )
        val c = GlimTheme.colors
        Column(Modifier.fillMaxWidth().glimSurface(c.stoneSurface2, glimOutline(c.shape.card)).padding(horizontal = GlimMetrics.space8, vertical = GlimMetrics.space6), Arrangement.spacedBy(GlimMetrics.space3)) {
            for (code in codes) BasicText(code, style = glimType(14.sp, 0f, color = c.stoneText).copy(fontFamily = FontFamily.Monospace))
        }
    }
}
