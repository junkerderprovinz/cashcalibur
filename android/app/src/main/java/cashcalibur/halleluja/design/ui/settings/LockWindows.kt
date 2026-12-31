package cashcalibur.halleluja.design.ui.settings

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.FactorKey
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.inFours
import cashcalibur.halleluja.design.logic.isAnyCode
import cashcalibur.halleluja.design.logic.isAppCode
import cashcalibur.halleluja.design.logic.qrOf
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Cap
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.IconBtn
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SaveFoot
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.copy
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.signInSentence
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType

@Composable
fun PasswordOffWindow() {
    val session = App.session
    val access = session.access
    val busy = rememberBusy()
    var current by remember { mutableStateOf("") }
    var wrong by remember { mutableStateOf(false) }
    var losing: List<String> by remember { mutableStateOf(emptyList()) }
    LaunchedEffect(Unit) {
        val facts = session.attempt(::signInSentence) { access.facts() } ?: return@LaunchedEffect
        losing = listOfNotNull(
            if (facts.me.twoFactor) t("Two-factor authentication goes off too.") else null,
            facts.passkeys.size.let { if (it == 0) null else t(if (it == 1) "{count} passkey is deleted too." else "{count} passkeys are deleted too.", "count" to it) },
        )
    }
    val remove = {
        session.run {
            busy.run {
                val gone = session.attempt(::signInSentence) {
                    try {
                        access.removePassword(current)
                    } catch (e: Refused) {
                        if (e.code != "wrongPassword") throw e
                        wrong = true
                        false
                    }
                }
                if (gone != true) return@run
                session.close()
                session.say(t("The password is gone. CashCalibur opens without a sign-in again."))
            }
        }
        Unit
    }
    SheetFrame(t("Remove the password?"), foot = { SaveFoot(t("Remove password"), GlimGlyphs.trash, current.isNotEmpty(), busy.on, remove) }) {
        Said(t("Without a password, anyone on your network can get to your accounts, and everything CashCalibur stores can be read again, including every new backup."))
        if (losing.isNotEmpty()) {
            Said(t("This happens as well:"))
            for (what in losing) Point(what)
        }
        Field(t("Current password"), current, { current = it; wrong = false }, typed = Typed.Password, focus = true, onDone = { if (current.isNotEmpty() && !busy.on) remove() })
        if (wrong) Wrong(t("The current password is wrong."))
    }
}

@Composable
fun FactorOnWindow(key: FactorKey) {
    val session = App.session
    val context = LocalContext.current
    val copied = t("Copied.")
    val owner = App.books.data.person.owner
    CodeWindow(
        t("Set up two-factor"), t("Code from the app"), t("Turn on"), GlimGlyphs.check, Typed.Digits, ::isAppCode,
        onCode = { code ->
            val codes = session.access.turnFactorOn(code)
            val on = t("Two-factor authentication is on.")
            if (codes.isEmpty()) {
                session.close()
                session.say(on)
            } else {
                session.open(Sheet.RecoveryCodes(codes, signIn = !owner, said = on))
            }
        },
    ) {
        QrPicture(key.uri, t("QR code for your authenticator app"), Modifier.align(Alignment.CenterHorizontally))
        Cap(t("To type in"))
        Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space4), verticalAlignment = Alignment.CenterVertically) {
            BasicText(inFours(key.secret), Modifier.weight(1f), glimType(14.sp, 0f, color = GlimTheme.colors.stoneText).copy(fontFamily = FontFamily.Monospace))
            IconBtn(t("Copy"), GlimGlyphs.copy) { context.copy(session, key.secret, copied, secret = true) }
        }
    }
}

@Composable
fun FactorOffWindow() {
    val session = App.session
    CodeWindow(
        t("Turn it off?"), t("Code from the app or a recovery code"), t("Turn off"), GlimGlyphs.close, Typed.Code, ::isAnyCode,
        onCode = {
            session.access.turnFactorOff(it)
            session.close()
            session.say(t("Two-factor authentication is off. Your password is enough again."))
        },
    ) { Said(t("Enter a code from your app or one of your recovery codes. After that the password alone is enough again.")) }
}

/** A window that wants a code. One that is wrong is said under its field. */
@Composable
private fun CodeWindow(
    title: String,
    field: String,
    action: String,
    glyph: GlimGlyphData,
    typed: Typed,
    fits: (String) -> Boolean,
    onCode: suspend (String) -> Unit,
    above: @Composable ColumnScope.() -> Unit,
) {
    val session = App.session
    val busy = rememberBusy()
    var code by remember { mutableStateOf("") }
    var wrong: String? by remember { mutableStateOf(null) }
    val go = {
        if (!fits(code)) {
            wrong = t("The code has six digits.")
        } else if (!busy.on) {
            session.run {
                busy.run {
                    session.attempt(::signInSentence) {
                        try {
                            onCode(code)
                        } catch (e: Refused) {
                            if (e.code != "wrongCode") throw e
                            wrong = signInSentence(e)
                        }
                    }
                }
            }
        }
    }
    SheetFrame(title, foot = { SaveFoot(action, glyph, code.isNotBlank(), busy.on, go) }) {
        above()
        Field(field, code, { code = it; wrong = null }, typed = typed, onDone = go)
        wrong?.let { Wrong(it) }
    }
}

private const val QUIET = 2
private val INK = Color(0xFF161616)

/** A code for a camera, which reads dark on white whatever the look is. */
@Composable
private fun QrPicture(text: String, name: String, modifier: Modifier = Modifier) {
    val modules = remember(text) { qrOf(text) }
    Canvas(
        modifier.size(208.dp).glimSurface(Color.White, glimOutline(GlimTheme.colors.shape.control)).semantics {
            contentDescription = name
            role = Role.Image
        },
    ) {
        val edge = size.width / (modules.size + QUIET * 2)
        modules.forEachIndexed { y, row ->
            row.forEachIndexed { x, dark -> if (dark) drawRect(INK, Offset((x + QUIET) * edge, (y + QUIET) * edge), Size(edge + 0.5f, edge + 0.5f)) }
        }
    }
}
