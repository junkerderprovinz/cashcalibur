package cashcalibur.halleluja.design.ui.signin

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Removed
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.SignInOptions
import cashcalibur.halleluja.design.data.Stage
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.Untrusted
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.Named
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.words.afterReset
import cashcalibur.halleluja.design.words.sentence
import cashcalibur.halleluja.design.words.signInSentence
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme

private enum class Step { Password, Code, Reset, Done }

/** What a step of the sign-in is doing: whether it waits for the server, and what that turned down. */
private class Attempt(private val staging: Staging?, private val run: (suspend () -> Unit) -> Unit) {
    var busy by mutableStateOf(false)
        private set
    var wrong: String? by mutableStateOf(null)
        private set
    var refusals by mutableIntStateOf(0)
        private set

    fun clear() {
        wrong = null
    }

    /** A key went into a field. */
    fun typed() {
        clear()
        staging?.tell { play.strike() }
    }

    private fun refuse(why: String) {
        wrong = why
        refusals++
        staging?.tell { play.refuse() }
    }

    fun start(what: suspend () -> Unit) {
        if (busy) return
        busy = true
        wrong = null
        run {
            try {
                what()
            } catch (e: Refused) {
                refuse(signInSentence(e))
            } catch (e: Untrusted) {
                refuse(sentence(Refused.OFFLINE))
            } finally {
                busy = false
            }
        }
    }
}

@Composable
private fun rememberAttempt(): Attempt {
    val session = App.session
    val staging = LocalStaging.current
    return remember(staging) { Attempt(staging) { what -> session.run(what) } }
}

@Composable
private fun Go(label: String, glyph: GlimGlyphData, attempt: Attempt, enabled: Boolean, place: Int, onClick: () -> Unit) {
    attempt.wrong?.let { Note(it, tone = GlimNoticeTone.Warn) }
    Btn(label, glyph, Modifier.control().rise(place).shakes(attempt.refusals), main = true, wide = true, enabled = enabled && !attempt.busy, busy = attempt.busy, onClick = onClick)
}

@Composable
private fun Back(place: Int, onClick: () -> Unit) = Btn(t("Back"), GlimGlyphs.back, Modifier.control().rise(place), wide = true, onClick = onClick)

/** A quiet line that acts, for what hardly anybody needs. */
@Composable
private fun Link(text: String, modifier: Modifier, enabled: Boolean, onClick: () -> Unit) =
    Box(modifier.heightIn(min = 44.dp).tap(enabled, onClick = onClick).padding(horizontal = GlimMetrics.space5), contentAlignment = Alignment.Center) {
        GlimText(text, step = GlimTextStep.Subline, color = GlimTheme.colors.run { if (enabled) stoneTextSub else stoneTextMuted }, textAlign = TextAlign.Center)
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
        attempt.clear()
        step = to
    }
    Way(attempt.refusals) {
        when (step) {
            Step.Password -> {
                val go = { attempt.start { if (access.signIn(password)) turn(Step.Code) } }
                Field(t("Password"), password, { password = it; attempt.typed() }, Modifier.control().rise(1), typed = Typed.Password, onDone = go)
                Go(t("Sign in"), GlimGlyphs.signIn, attempt, password.isNotEmpty(), 2, go)
                Link(t("Forgot your password?"), Modifier.align(Alignment.CenterHorizontally).rise(3), !attempt.busy) { attempt.start { access.askForReset(); turn(Step.Reset) } }
            }
            Step.Code -> {
                val go = { attempt.start { access.signInWithCode(code) } }
                Said(t("Phone not at hand? Then use one of your recovery codes."), Modifier.rise(1))
                Field(t("Code from your authenticator app"), code, { code = it; attempt.typed() }, Modifier.control().rise(2), typed = Typed.Code, focus = true, onDone = go)
                Go(t("Sign in"), GlimGlyphs.signIn, attempt, code.isNotBlank(), 3, go)
                Back(4) { turn(Step.Password) }
            }
            Step.Reset -> {
                val go = { attempt.start { removed = access.reset(code, next); turn(Step.Done) } }
                Named(
                    t("Recovery code or code from the log"),
                    t("If you have no recovery code left, use the code that was written to the log a moment ago. In Unraid, open the Docker tab, click the CashCalibur icon and then Logs. Anywhere else, docker logs shows you the code. It's valid for ten minutes. Only the password CashCalibur was set up with can be reset this way."),
                    Modifier.fillMaxWidth().rise(1),
                )
                Field(t("Recovery code or code from the log"), code, { code = it; attempt.typed() }, Modifier.control().rise(1), typed = Typed.Code, focus = true)
                Field(t("New password"), next, { next = it; attempt.typed() }, Modifier.control().rise(2), typed = Typed.NewPassword, onDone = go)
                if (next.length in 1 until options.minPassword) Note(t("Under {min} characters. That works, but a longer password is harder to guess.", "min" to options.minPassword))
                Go(t("Set a password"), GlimGlyphs.key, attempt, code.isNotBlank() && next.isNotEmpty(), 3, go)
                Back(4) { turn(Step.Password) }
            }
            Step.Done -> {
                Note("${t("Your new password is set.")} ${afterReset(removed)}", Modifier.rise(1), tone = GlimNoticeTone.Ok)
                Go(t("Continue"), GlimGlyphs.forward, attempt, enabled = true, 2) {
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
    Way(attempt.refusals) {
        Said(t("CashCalibur is running on another server now and can't open the data there yet. Enter the password of the person who set up CashCalibur, or one of their recovery codes. Once is enough."), Modifier.rise(1))
        Field(t("Password or recovery code"), secret, { secret = it; attempt.typed() }, Modifier.control().rise(2), typed = Typed.Password, onDone = go)
        Go(t("Open the data"), GlimGlyphs.unlock, attempt, secret.isNotEmpty(), 3, go)
    }
}
