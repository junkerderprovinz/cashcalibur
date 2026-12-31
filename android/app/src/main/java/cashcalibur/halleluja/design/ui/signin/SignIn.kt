package cashcalibur.halleluja.design.ui.signin

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Removed
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.SignInOptions
import cashcalibur.halleluja.design.data.Stage
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.Untrusted
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.Logo
import cashcalibur.halleluja.design.ui.Named
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.words.afterReset
import cashcalibur.halleluja.design.words.sentence
import cashcalibur.halleluja.design.words.signInSentence
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType

private enum class Step { Password, Code, Reset, Done }

/** What a step of the sign-in is doing: whether it waits for the server, and what that turned down. */
private class Attempt(private val run: (suspend () -> Unit) -> Unit) {
    var busy by mutableStateOf(false)
        private set
    var wrong: String? by mutableStateOf(null)

    fun start(what: suspend () -> Unit) {
        if (busy) return
        busy = true
        wrong = null
        run {
            try {
                what()
            } catch (e: Refused) {
                wrong = signInSentence(e)
            } catch (e: Untrusted) {
                wrong = sentence(Refused.OFFLINE)
            } finally {
                busy = false
            }
        }
    }
}

@Composable
private fun rememberAttempt(): Attempt {
    val session = App.session
    return remember { Attempt { what -> session.run(what) } }
}

/** The card with the logo that every way in stands on. */
@Composable
private fun Way(content: @Composable ColumnScope.() -> Unit) = Scene {
    val c = GlimTheme.colors
    Column(
        Modifier
            .widthIn(max = 380.dp)
            .fillMaxWidth()
            .glimSurface(c.surfaceOverlay, glimOutline(c.shape.card), GlimTheme.lighting.modal)
            .padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Logo(96.dp)
        BasicText("CashCalibur", Modifier.padding(bottom = 8.dp).semantics { heading() }, glimType(26.sp, 0f, GlimType.regular, c.stoneText).copy(fontFamily = NAME_FACE))
        content()
    }
}

@Composable
private fun Go(label: String, glyph: GlimGlyphData, attempt: Attempt, enabled: Boolean, onClick: () -> Unit) {
    attempt.wrong?.let { Note(it, tone = GlimNoticeTone.Warn) }
    Btn(label, glyph, main = true, wide = true, enabled = enabled && !attempt.busy, busy = attempt.busy, onClick = onClick)
}

/** Signs in with the password and, where that is on, a code of the second factor. A forgotten password is set anew here. */
@Composable
fun SignIn() {
    val session = App.session
    val access = session.access
    val attempt = rememberAttempt()
    var step by remember { mutableStateOf(Step.Password) }
    var password by remember { mutableStateOf("") }
    var code by remember { mutableStateOf("") }
    var next by remember { mutableStateOf("") }
    var options by remember { mutableStateOf(SignInOptions()) }
    var removed by remember { mutableStateOf(Removed()) }
    LaunchedEffect(Unit) { session.attempt { access.options() }?.let { options = it } }
    val turn = { to: Step ->
        code = ""
        next = ""
        attempt.wrong = null
        step = to
    }
    Way {
        when (step) {
            Step.Password -> {
                val go = { attempt.start { if (access.signIn(password)) turn(Step.Code) } }
                Field(t("Password"), password, { password = it; attempt.wrong = null }, glyph = GlimGlyphs.key, typed = Typed.Password, onDone = go)
                Go(t("Sign in"), GlimGlyphs.signIn, attempt, password.isNotEmpty(), go)
                Btn(t("Forgot your password?"), GlimGlyphs.forgotPassword, wide = true, enabled = !attempt.busy) { attempt.start { access.askForReset(); turn(Step.Reset) } }
            }
            Step.Code -> {
                val go = { attempt.start { access.signInWithCode(code) } }
                Said(t("Phone not at hand? Then use one of your recovery codes."))
                Field(t("Code from your authenticator app"), code, { code = it; attempt.wrong = null }, glyph = GlimGlyphs.tabSecurity, typed = Typed.Code, focus = true, onDone = go)
                Go(t("Sign in"), GlimGlyphs.signIn, attempt, code.isNotBlank(), go)
                Btn(t("Back"), GlimGlyphs.back, wide = true) { turn(Step.Password) }
            }
            Step.Reset -> {
                val go = { attempt.start { removed = access.reset(code, next); turn(Step.Done) } }
                Named(
                    t("Recovery code or code from the log"),
                    t("If you have no recovery code left, use the code that was written to the log a moment ago. In Unraid, open the Docker tab, click the CashCalibur icon and then Logs. Anywhere else, docker logs shows you the code. It's valid for ten minutes. Only the password CashCalibur was set up with can be reset this way."),
                    Modifier.fillMaxWidth(),
                )
                Field(t("Recovery code or code from the log"), code, { code = it; attempt.wrong = null }, glyph = GlimGlyphs.tabSecurity, typed = Typed.Code, focus = true)
                Field(t("New password"), next, { next = it; attempt.wrong = null }, glyph = GlimGlyphs.key, typed = Typed.NewPassword, onDone = go)
                if (next.length in 1 until options.minPassword) Note(t("Under {min} characters. That works, but a longer password is harder to guess.", "min" to options.minPassword))
                Go(t("Set a password"), GlimGlyphs.key, attempt, code.isNotBlank() && next.isNotEmpty(), go)
                Btn(t("Back"), GlimGlyphs.back, wide = true) { turn(Step.Password) }
            }
            Step.Done -> {
                Note("${t("Your new password is set.")} ${afterReset(removed)}", tone = GlimNoticeTone.Ok)
                Go(t("Continue"), GlimGlyphs.forward, attempt, enabled = true) {
                    attempt.start {
                        session.enter()
                        if (session.stage != Stage.Ready) return@start
                        val me = access.me()
                        if (me.recoveryLeft == 0) session.open(Sheet.Codes(had = false))
                    }
                }
            }
        }
    }
}

/** A server on another machine lacks what kept its key, so it needs the password once before it can show the sign-in. */
@Composable
fun Moved() {
    val access = App.session.access
    val attempt = rememberAttempt()
    var secret by remember { mutableStateOf("") }
    val go = { attempt.start { access.unlock(secret) } }
    Way {
        Said(t("CashCalibur is running on another server now and can't open the data there yet. Enter the password of the person who set up CashCalibur, or one of their recovery codes. Once is enough."))
        Field(t("Password or recovery code"), secret, { secret = it; attempt.wrong = null }, glyph = GlimGlyphs.key, typed = Typed.Password, onDone = go)
        Go(t("Open the data"), GlimGlyphs.unlock, attempt, secret.isNotEmpty(), go)
    }
}
