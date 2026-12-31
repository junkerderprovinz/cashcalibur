package cashcalibur.halleluja.design.ui

import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Phone
import cashcalibur.halleluja.design.data.Question
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Stage
import cashcalibur.halleluja.design.net.PictureCache
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.addressFrom
import cashcalibur.halleluja.design.ui.accounts.ConfirmBank
import cashcalibur.halleluja.design.ui.accounts.tellOfBank
import cashcalibur.halleluja.design.ui.signin.Moved
import cashcalibur.halleluja.design.ui.signin.SignIn
import cashcalibur.halleluja.design.ui.signin.Threshold
import cashcalibur.halleluja.design.words.signInSentence
import cashcalibur.halleluja.design.words.t
import coil3.ImageLoader
import coil3.network.okhttp.OkHttpNetworkFetcherFactory
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimGrain
import kotlinx.coroutines.cancel

/** The whole app. [onUnlock] asks for the screen lock of the phone. */
@Composable
fun Root(phone: Phone, onUnlock: () -> Unit) = key(phone.turn) {
    CompositionLocalProvider(LocalPhone provides phone) {
        LookTheme(phone.look) {
            Box(Modifier.fillMaxSize().background(GlimTheme.colors.stoneGround).glimGrain()) {
                val session = phone.session
                if (session == null) {
                    ForgetReceipts()
                    Join()
                } else {
                    key(session) { AtServer(session, onUnlock) }
                }
            }
        }
    }
}

@Composable
private fun AtServer(session: Session, onUnlock: () -> Unit) {
    val context = LocalContext.current.applicationContext
    val pictures = remember { ImageLoader.Builder(context).components { add(OkHttpNetworkFetcherFactory({ session.server.http }, { PictureCache })) }.build() }
    DisposableEffect(pictures) { onDispose(pictures::shutdown) }
    CompositionLocalProvider(LocalSession provides session, LocalPictures provides pictures) {
        Threshold(session.stage) {
            when (session.stage) {
                Stage.Loading -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { Logo(96.dp) }
                Stage.Locked -> {
                    ForgetReceipts()
                    SignIn()
                }
                Stage.Moved -> Moved()
                Stage.Renewing -> Screen(t("CashCalibur is being encrypted again."), glyph = GlimGlyphs.tabSecurity) {
                    Middle(t("This usually takes only a few minutes. After that it carries on here by itself."))
                }
                Stage.Offline -> Screen(t("The server isn't answering."), glyph = GlimGlyphs.cloud, foot = { Again(); Elsewhere() }) { Middle(t("Is it running, and are you on its network?")) }
                Stage.Stranger -> Screen(t("There's no password here yet."), glyph = GlimGlyphs.tabSecurity, foot = { Again(); Elsewhere() }) {
                    Middle(t("Open CashCalibur once at its address in your home network, for example the IP of the server, and set a password under Settings > Lock. After that it also works at {host}.", "host" to session.server.address.host))
                }
                Stage.Untrusted -> Untrusted(session)
                Stage.Ready -> Ready(session, onUnlock)
            }
        }
    }
}

@Composable
private fun Ready(session: Session, onUnlock: () -> Unit) {
    val locked = App.phone.cover.locked
    var begun by remember { mutableStateOf(!locked) }
    if (!locked) begun = true
    LaunchedEffect(session.consent.cameBack) { session.tellOfBank() }
    if (begun) {
        Box(if (locked) Modifier.clearAndSetSemantics {} else Modifier) {
            val waiting = session.consent.bank
            if (waiting != null) ConfirmBank(waiting) else if (session.view.starting || session.books.data.categories.isEmpty()) StartPage() else Shell()
            WindowHost(session.access.question, { session.access.question?.cancel() }) { AskPassword(it) }
        }
    }
    if (locked) Cover(onUnlock)
}

@Composable
private fun Middle(text: String) = Said(text, align = TextAlign.Center)

@Composable
private fun Again() {
    val session = App.session
    Btn(t("Try again"), GlimGlyphs.refresh, main = true, wide = true) { session.run { session.sync() } }
}

@Composable
private fun Elsewhere() {
    val phone = App.phone
    Btn(t("Use another server"), GlimGlyphs.server, wide = true) { phone.part() }
}

/** Where somebody names the server the app belongs to. */
@Composable
private fun Join() {
    val phone = App.phone
    var typed by rememberSaveable { mutableStateOf("") }
    var wrong by rememberSaveable { mutableStateOf(false) }
    val go = {
        val address = addressFrom(typed)
        if (address == null) wrong = true else phone.join(address)
    }
    Screen(
        t("Where is your CashCalibur?"),
        logo = true,
        foot = { Btn(t("Connect"), GlimGlyphs.link, main = true, wide = true, enabled = typed.isNotBlank(), onClick = go) },
    ) {
        Middle(t("CashCalibur runs on your own server. Enter the address you open it with in the browser."))
        Field(t("Address of your server"), typed, { typed = it; wrong = false }, glyph = GlimGlyphs.server, hint = "192.168.1.20:4480", typed = Typed.Address, onDone = go)
        if (wrong) Note(t("That isn't an address. It looks like 192.168.1.20:4480 or money.example.com."), tone = GlimNoticeTone.Warn)
    }
}

/** The server shows a certificate Android does not know, which somebody has to compare before the app talks to it. */
@Composable
private fun Untrusted(session: Session) {
    val phone = App.phone
    val print = session.fingerprint.orEmpty()
    Screen(
        t("Is this your server?"),
        glyph = GlimGlyphs.tabSecurity,
        foot = {
            Btn(t("They match, connect"), GlimGlyphs.check, main = true, wide = true) { phone.join(session.server.address, print) }
            Elsewhere()
        },
    ) {
        Middle(t("The server at {host} made its certificate itself, so Android can't check it. Open the same address in the browser of your computer, look at the certificate there and compare its SHA-256 fingerprint with this one.", "host" to session.server.address.host))
        Figure(print.chunked(24).joinToString("\n") { it.trimEnd(':') }, size = 13.sp, weight = GlimType.regular, align = TextAlign.Center)
        Note(t("If the two differ, someone may be reading along. Don't connect in that case."), tone = GlimNoticeTone.Warn)
    }
}

/** Covers the app until the phone has recognised its owner. */
@Composable
private fun Cover(onUnlock: () -> Unit) {
    val phone = App.phone
    val session = App.session
    val activity = LocalActivity.current
    val focus = LocalFocusManager.current
    LaunchedEffect(Unit) {
        focus.clearFocus()
        onUnlock()
    }
    BackHandler { activity?.moveTaskToBack(true) }
    // Takes every touch, so that none reaches the page below.
    Box(Modifier.fillMaxSize().background(GlimTheme.colors.stoneGround).pointerInput(Unit) {}) {
        Screen(
            t("CashCalibur is locked."),
            glyph = GlimGlyphs.tabSecurity,
            foot = {
                Btn(t("Unlock"), GlimGlyphs.check, main = true, wide = true, onClick = onUnlock)
                Btn(t("Sign in with your password"), GlimGlyphs.key, wide = true) {
                    phone.cover.unlocked()
                    session.run {
                        session.signOut()
                        // Without a password on the server nothing else could open the cover again.
                        if (session.stage == Stage.Ready) phone.lock = false
                    }
                }
            },
        )
    }
}

/** The question for the password before a sensitive change. */
@Composable
private fun AskPassword(asked: Question) {
    val session = App.session
    var password by remember { mutableStateOf("") }
    var code by remember { mutableStateOf("") }
    var wrong: String? by remember { mutableStateOf(null) }
    var busy by remember { mutableStateOf(false) }
    val ready = !busy && password.isNotEmpty() && (!asked.code || code.isNotBlank())
    val go = {
        if (ready) {
            busy = true
            session.run {
                try {
                    session.access.answer(asked, password, code)
                } catch (e: Refused) {
                    wrong = signInSentence(e)
                }
                busy = false
            }
        }
    }
    SheetFrame(
        t("Your password, please"),
        foot = {
            Btn(t("Cancel"), GlimGlyphs.close, onClick = asked::cancel)
            Btn(t("Continue"), GlimGlyphs.forward, main = true, enabled = ready, busy = busy) { go() }
        },
    ) {
        Said(if (asked.code) t("You signed in a while ago. Enter your password and a code to carry on.") else t("You signed in a while ago. Enter your password to carry on."))
        Field(t("Password"), password, { password = it; wrong = null }, glyph = GlimGlyphs.key, typed = Typed.Password, focus = true, onDone = if (asked.code) null else ({ go() }))
        if (asked.code) Field(t("Code from your authenticator app"), code, { code = it; wrong = null }, glyph = GlimGlyphs.tabSecurity, typed = Typed.Code, onDone = { go() })
        wrong?.let { Note(it, tone = GlimNoticeTone.Warn) }
    }
}
