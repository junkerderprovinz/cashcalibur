package cashcalibur.halleluja.design.ui.settings

import android.app.KeyguardManager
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.LockFacts
import cashcalibur.halleluja.design.data.Removed
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.SignedIn
import cashcalibur.halleluja.design.data.Stage
import cashcalibur.halleluja.design.logic.count
import cashcalibur.halleluja.design.logic.deviceOf
import cashcalibur.halleluja.design.logic.isPhone
import cashcalibur.halleluja.design.logic.moment
import cashcalibur.halleluja.design.logic.others
import cashcalibur.halleluja.design.logic.passkeyLine
import cashcalibur.halleluja.design.logic.sessionLine
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.fingerprint
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.GlyphBtn
import cashcalibur.halleluja.design.ui.Named
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.Typing
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.afterReset
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.signInSentence
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimBadge
import io.github.junkerderprovinz.glimstone.GlimBadgeTone
import io.github.junkerderprovinz.glimstone.GlimButtonRow
import io.github.junkerderprovinz.glimstone.GlimEmptyState
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimPictures
import io.github.junkerderprovinz.glimstone.GlimSwitch
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface

/** The page about who gets in, which is read anew after every change to it. */
@Composable
internal fun Lock() {
    val phone = App.phone
    val session = App.session
    val books = App.books
    var facts: LockFacts? by remember { mutableStateOf(null) }
    var isLost by remember { mutableStateOf(false) }
    var tries by remember { mutableIntStateOf(0) }
    LaunchedEffect(session.access.changes, books.data.rev, tries) {
        isLost = false
        val said = session.attempt(::signInSentence) { session.access.facts() }
        if (said == null) isLost = true else facts = said
        if (session.stage == Stage.Ready && !session.books.data.locked && phone.lock) phone.lock = false
    }
    val known = facts
    if (known == null) {
        if (isLost) Btn(t("Try again"), GlimGlyphs.retry, wide = true) { tries++ } else Typing()
        return
    }
    SignInCard(known)
    if (known.encryption != null) EncryptionCard(known.encryption, place = 5)
    SessionsCard(known, place = if (known.encryption == null) 5 else 6)
}

/** One way to get in, or one device that did. Its [glyph] stands on a tile, and what can be done about it at the end. */
@Composable
internal fun Way(name: String, glyph: GlimGlyphData, status: String? = null, hint: String? = null, badge: String? = null, tone: GlimBadgeTone = GlimBadgeTone.Ok, end: (@Composable () -> Unit)? = null) {
    val c = GlimTheme.colors
    val shape = glimOutline(c.shape.card)
    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min).heightIn(min = 72.dp).clip(shape).glimSurface(c.stoneSurface2, shape)) {
        Box(Modifier.width(56.dp).fillMaxHeight().glimSurface(c.accent, glimOutline(0f)), contentAlignment = Alignment.Center) { GlimGlyph(glyph, size = 24.dp, color = c.accentContrast) }
        Column(Modifier.weight(1f).padding(GlimMetrics.space6), Arrangement.spacedBy(GlimMetrics.space3, Alignment.CenterVertically)) {
            Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space4), verticalAlignment = Alignment.CenterVertically) {
                Named(name, hint, Modifier.weight(1f).semantics { heading() }, weight = GlimType.strong)
                if (badge != null) GlimBadge(badge, tone = tone)
                if (status == null) end?.invoke()
            }
            if (status != null) {
                GlimText(status, step = GlimTextStep.Subline, color = c.stoneTextSub)
                if (end != null) Row(Modifier.align(Alignment.End), Arrangement.spacedBy(GlimMetrics.space4), Alignment.CenterVertically) { end() }
            }
        }
    }
}

@Composable
private fun SignInCard(facts: LockFacts) {
    val open = !facts.me.password
    var editing by rememberSaveable(open) { mutableStateOf(false) }
    Card(t("Sign-in"), if (open) t("Without a password, anyone on your network can get to your accounts.") else null, 4) {
        Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) {
            if (editing) {
                PasswordForm(facts) { editing = false }
            } else if (open) {
                GlimEmptyState(t("No password yet"), Modifier.fillMaxWidth(), art = GlimPictures.signinPassword, nested = true)
            } else {
                PasswordWay(facts) { editing = true }
            }
            if (open) {
                if (!editing) Btn(t("Set a password"), GlimGlyphs.key, main = true, wide = true) { editing = true }
                Later(t("Set up two-factor"), GlimGlyphs.phone)
                Later(t("Open with your fingerprint"), GlimGlyphs.fingerprint)
            } else {
                if (facts.me.twoFactor) FactorWay(facts.me)
                for (p in facts.passkeys) Way(p.name.ifEmpty { t("Passkey") }, GlimGlyphs.passkey, listOf(t("Added {when}", "when" to moment(p.added)), passkeyLine(p)).joinToString(" \u00b7 "))
                ScreenLockWay()
                if (facts.me.owner) AskSwitch(facts.me.askPassword)
                if (!facts.me.twoFactor) FactorStart(Modifier.align(Alignment.End))
            }
        }
    }
}

/** What waits for a password. */
@Composable
private fun Later(name: String, glyph: GlimGlyphData) = Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space2)) {
    Btn(name, glyph, wide = true, enabled = false) {}
    GlimText(t("This works once you've set a password."), step = GlimTextStep.Meta, color = GlimTheme.colors.stoneTextSub)
}

/** What a new password costs besides the other sessions. */
private fun losing(passkeys: Int) = if (passkeys == 0) "" else " " + plural(passkeys, "Your passkey is deleted in the process.", "Your {n} passkeys are deleted in the process.")

@Composable
private fun PasswordWay(facts: LockFacts, onEdit: () -> Unit) {
    val session = App.session
    val hint = t("It's hard to guess from {min} characters up. When you change it, all other devices are signed out.", "min" to facts.minPassword) + losing(facts.passkeys.size)
    Way(t("Password"), GlimGlyphs.key, hint = hint) {
        if (facts.me.owner) GlyphBtn(t("Remove password"), GlimGlyphs.keyRevoke) { session.open(Sheet.PasswordOff) }
        GlyphBtn(t("Change"), GlimGlyphs.pencil, onClick = onEdit)
    }
}

@Composable
private fun PasswordForm(facts: LockFacts, onDone: () -> Unit) {
    val session = App.session
    val access = session.access
    val had = facts.me.password
    val busy = rememberBusy()
    var current by remember { mutableStateOf("") }
    var next by remember { mutableStateOf("") }
    var again by remember { mutableStateOf("") }
    var wrong by remember { mutableStateOf(false) }
    val ready = next.isNotEmpty() && next == again && (!had || current.isNotEmpty())
    val save = {
        session.run {
            busy.run {
                val short = session.attempt(::signInSentence) {
                    try {
                        access.setPassword(next, current.takeIf { had })
                    } catch (e: Refused) {
                        if (e.code != "wrongPassword") throw e
                        wrong = true
                        null
                    }
                } ?: return@run
                val said = if (!had) t("The password is set. From now on CashCalibur asks for it.") else if (facts.passkeys.isEmpty()) t("The password is saved. All other devices are signed out.") else "${t("The password is saved.")} ${afterReset(Removed(facts.passkeys.size))}"
                session.say(if (short) "$said ${t("A longer one would be harder to guess.")}" else said)
                onDone()
                session.attempt { access.offerCodes() }
            }
        }
        Unit
    }
    Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) {
        if (had) {
            Field(t("Current password"), current, { current = it; wrong = false }, typed = Typed.Password, focus = true)
            if (wrong) Wrong(t("The current password is wrong."))
        }
        Field(t("New password"), next, { next = it }, typed = Typed.NewPassword, focus = !had)
        if (next.length in 1 until facts.minPassword) GlimText(t("Under {min} characters. That works, but a longer password is harder to guess.", "min" to facts.minPassword), step = GlimTextStep.Subline, color = GlimTheme.colors.stoneTextSub)
        Field(t("Confirm password"), again, { again = it }, typed = Typed.NewPassword, onDone = { if (ready && !busy.on) save() })
        if (again.isNotEmpty() && !next.startsWith(again)) Wrong(t("The passwords do not match"))
        GlimButtonRow(Modifier.padding(top = GlimMetrics.space4)) {
            Btn(t("Cancel"), GlimGlyphs.close, onClick = onDone)
            Btn(t("Save password"), GlimGlyphs.save, main = true, enabled = ready, busy = busy.on, onClick = save)
        }
    }
}

/** Says under a field what does not fit in it, also to somebody who cannot see it. */
@Composable
internal fun Wrong(text: String) = GlimText(text, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, GlimTextStep.Subline, color = GlimTheme.colors.statusFailText)

@Composable
private fun FactorStart(modifier: Modifier) {
    val session = App.session
    val busy = rememberBusy()
    Btn(t("Set up two-factor"), GlimGlyphs.shieldOn, modifier, busy = busy.on) {
        session.run { busy.run { session.attempt(::signInSentence) { session.access.startFactor() }?.let { session.open(Sheet.FactorOn(it)) } } }
    }
}

@Composable
private fun FactorWay(me: SignedIn) {
    val session = App.session
    val access = session.access
    val busy = rememberBusy()
    // The owner finds the codes with the encryption, which has the same ones.
    val left = if (me.owner) null else "${t("Recovery codes")}: ${t("{count} left", "count" to me.recoveryLeft)}"
    Way(t("Two-factor authentication"), GlimGlyphs.phone, left, badge = t("On")) {
        if (!me.owner) {
            Btn(t("New codes"), GlimGlyphs.recovery, busy = busy.on) {
                session.run {
                    busy.run {
                        session.attempt(::signInSentence) { access.newFactorCodes() }?.let { session.open(Sheet.RecoveryCodes(it, signIn = true, said = t("The new codes are valid, the old ones no longer work."))) }
                    }
                }
            }
        }
        Btn(t("Turn off"), GlimGlyphs.close) { session.open(Sheet.FactorOff) }
    }
}

/** The app opens with the screen lock of the phone, which knows a finger or a face. */
@Composable
private fun ScreenLockWay() {
    val phone = App.phone
    val session = App.session
    val guard = LocalContext.current.getSystemService(KeyguardManager::class.java)
    val name = t("Open with your fingerprint")
    Way(name, GlimGlyphs.fingerprint, hint = t("On this device CashCalibur asks for your finger or your face when you open it. That keeps curious eyes away but is no replacement for a password.")) {
        GlimSwitch(name, phone.lock, { on -> if (on && !guard.isDeviceSecure) session.say(t("Set up a screen lock on your phone first.")) else phone.lock = on }, hideLabel = true)
    }
}

@Composable
private fun AskSwitch(asks: Boolean) {
    val session = App.session
    var sent: Boolean? by remember(asks) { mutableStateOf(null) }
    val needs = if (App.books.others.isEmpty()) {
        t("A new passkey, two-factor authentication, new recovery codes and restoring a backup need a sign-in from the last ten minutes.")
    } else {
        t("A new passkey, two-factor authentication, new recovery codes, restoring a backup and sharing your accounts need a sign-in from the last ten minutes.")
    }
    val older = t("If it's older, your password is enough here. With two-factor authentication on, a code is needed as well. If you switch this off, you have to sign out and back in instead.")
    SwitchRow(t("Ask for the password before changes"), sent ?: asks, hint = "$needs $older") { on ->
        sent = on
        session.run {
            if (session.attempt(::signInSentence) { session.access.askForPassword(on) } != true) {
                sent = null
                return@run
            }
            session.say(if (on) t("From now on CashCalibur asks for your password before sensitive changes.") else t("CashCalibur no longer asks. For sensitive changes you then have to sign in again."))
        }
    }
}

@Composable
private fun SessionsCard(facts: LockFacts, place: Int) = Card(t("Sessions"), t("All the devices you're signed in on right now."), place) {
    val session = App.session
    if (!facts.me.password) {
        GlimEmptyState(t("This works once you've set a password."), Modifier.fillMaxWidth(), art = GlimPictures.signinSessionsWaiting, nested = true)
        return@Card
    }
    val busy = rememberBusy()
    fun end(done: String, run: suspend () -> Unit) {
        session.run { busy.run { session.attempt(::signInSentence) { run() }?.let { session.say(done) } } }
    }
    Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) {
        for (s in facts.sessions) {
            val done = t("The device is signed out.")
            val out: @Composable () -> Unit = { GlyphBtn(t("Sign out"), GlimGlyphs.signOut, enabled = !busy.on) { end(done) { session.access.endSession(s.id) } } }
            Way(deviceOf(s.agent), if (isPhone(s.agent)) GlimGlyphs.phone else GlimGlyphs.laptop, sessionLine(s), badge = if (s.current) t("This device") else null, tone = GlimBadgeTone.Active, end = out.takeIf { !s.current })
        }
        if (facts.sessions.size > 1) {
            val done = t("All other devices are signed out.")
            Btn(t("Sign out all others"), GlimGlyphs.signOut, Modifier.align(Alignment.End), enabled = !busy.on) { end(done) { session.access.endOtherSessions() } }
        }
    }
}
