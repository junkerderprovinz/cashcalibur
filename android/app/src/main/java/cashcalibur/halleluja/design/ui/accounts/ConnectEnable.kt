package cashcalibur.halleluja.design.ui.accounts

import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.logic.BankLimit
import cashcalibur.halleluja.design.logic.Listed
import cashcalibur.halleluja.design.logic.applicationIn
import cashcalibur.halleluja.design.logic.countriesIn
import cashcalibur.halleluja.design.logic.countryName
import cashcalibur.halleluja.design.logic.fileOnly
import cashcalibur.halleluja.design.logic.findBanks
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.net.refusalOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.BankTile
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.ForwardFoot
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Nothing
import cashcalibur.halleluja.design.ui.Option
import cashcalibur.halleluja.design.ui.Picked
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SearchField
import cashcalibur.halleluja.design.ui.Select
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.Typing
import cashcalibur.halleluja.design.ui.browse
import cashcalibur.halleluja.design.ui.copy
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberFilePick
import cashcalibur.halleluja.design.words.sentence
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import java.util.Locale
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

private sealed interface EnableStep {
    data object Wait : EnableStep
    data object SetUp : EnableStep
    data class Left(val address: Boolean, val accounts: Boolean) : EnableStep
    data object Banks : EnableStep
    data class ToBank(val bank: Listed) : EnableStep
}

@Serializable
private class EnableReady(val ready: Boolean)

/** What Enable Banking says about the access: whether the accounts are linked there and the way back is allowed. */
@Serializable
private class EnableAccess(val active: Boolean, val allowed: Boolean)

private suspend inline fun <reified T> Session.fetch(path: String): T = WIRE.decodeFromJsonElement(server.ask("GET", path))

/** Hands over to the page of the bank, which sends the answer to the server once the person has decided. */
private suspend fun Session.leaveFor(what: Map<String, Any?>, context: Context) {
    val way = attempt { server.ask("POST", "enable/start", jsonOf(what + ("address" to server.origin)) as JsonObject) } ?: return
    consent.leaving()
    if (context.browse(this, way.jsonObject.getValue("url").jsonPrimitive.content)) close() else consent.drop()
}

@Composable
private fun ToBank(name: String, what: Map<String, Any?>, isNew: Boolean, back: () -> Unit, frame: Frame) {
    val session = App.session
    val context = LocalContext.current
    val busy = rememberBusy()
    val go: () -> Unit = { session.run { busy.run { session.leaveFor(what, context) } } }
    frame(
        FrameParts(name, back = back, foot = { ForwardFoot(back, t("To the bank"), GlimGlyphs.externalLink, busy = busy.on, onForward = go) }) {
            Said(t("Next you sign in at your bank and allow reading. The app can't transfer any money."))
            BankLimit.of(name)?.text?.let { Note(it) }
            if (isNew) HandHint()
        },
    )
}

/** Allows the access to a bank again that is here already. */
@Composable
internal fun RenewEnable(bank: String, way: Way, frame: Frame) = ToBank(bank, mapOf("renew" to bank), isNew = false, way.back, frame)

/** Works for every bank that Enable Banking reaches, once the person has their own access there. */
@Composable
internal fun ByEnable(way: Way, byFile: (String) -> Unit, frame: Frame) {
    val session = App.session
    var at: EnableStep by remember { mutableStateOf(EnableStep.Wait) }
    var banks: List<Listed>? by remember { mutableStateOf(null) }
    var trouble: String? by remember { mutableStateOf(null) }
    suspend fun load() {
        trouble = null
        at = EnableStep.Banks
        val why = refusalOf { banks = session.fetch("enable/banks") } ?: return
        if (why == "enable_missing") at = EnableStep.SetUp else trouble = why
    }
    LaunchedEffect(Unit) {
        val why = refusalOf { if (session.fetch<EnableReady>("enable").ready) load() else at = EnableStep.SetUp } ?: return@LaunchedEffect
        trouble = why
        at = EnableStep.Banks
    }
    val again: () -> Unit = { session.run { load() } }
    when (val now = at) {
        EnableStep.Wait -> frame(FrameParts("Enable Banking", back = way.back) { Typing() })
        EnableStep.SetUp ->
            if (App.books.data.person.owner) {
                SetUp(way.back, { access -> if (access.active && access.allowed) load() else at = EnableStep.Left(address = !access.allowed, accounts = !access.active) }, frame)
            } else {
                OwnersPart("Enable Banking", t("Access to Enable Banking is still missing here. It's best to ask whoever set up CashCalibur. After that you can connect your bank."), way.back, frame)
            }
        is EnableStep.Left -> StillMissing(now, { at = EnableStep.SetUp }, again, frame)
        EnableStep.Banks -> BankChoice(way, banks, trouble, again, { at = EnableStep.SetUp }, byFile, frame) { at = EnableStep.ToBank(it) }
        is EnableStep.ToBank -> now.bank.let { bank ->
            ToBank(bank.name, mapOf("bank" to bank.name, "country" to bank.country, "business" to !bank.personal), isNew = true, { at = EnableStep.Banks }, frame)
        }
    }
}

private const val APPLICATIONS = "https://enablebanking.com/cp/applications"

@Composable
private fun ToEnable() {
    val session = App.session
    val context = LocalContext.current
    Btn(t("Open Enable Banking"), GlimGlyphs.externalLink, wide = true) { context.browse(session, APPLICATIONS) }
}

/** Something to enter at Enable Banking, which a tap copies. */
@Composable
private fun Copied(name: String, text: String) {
    val session = App.session
    val context = LocalContext.current
    ListRow(name, sub = text, end = { GlimGlyph(GlimGlyphs.copy, size = 18.dp, color = GlimTheme.colors.stoneTextSub) }) { context.copy(session, text, t("{what} is copied.", "what" to name)) }
}

@Composable
private fun ReturnAddress() = Copied(t("Redirect URL"), "${App.session.server.origin}/api/enable/return")

@Composable
private fun Step(n: Int, title: String, text: String, content: @Composable ColumnScope.() -> Unit) = Row(Modifier.padding(top = GlimMetrics.space3), Arrangement.spacedBy(GlimMetrics.space6)) {
    val c = GlimTheme.colors
    Box(Modifier.size(28.dp).background(c.accent, CircleShape).clearAndSetSemantics {}, Alignment.Center) { GlimText("$n", step = GlimTextStep.Subline, weight = GlimType.strong, color = c.accentContrast) }
    Column(Modifier.weight(1f), Arrangement.spacedBy(GlimMetrics.space4)) {
        Box(Modifier.heightIn(min = 28.dp), Alignment.CenterStart) { GlimText(title, Modifier.semantics { heading() }, weight = GlimType.strong) }
        Remark(text)
        content()
    }
}

/** Asks for the ID that a renamed file does not tell, and brings the field into view. */
@Composable
private fun ApplicationField(app: String, onChange: (String) -> Unit) {
    val place = remember { BringIntoViewRequester() }
    LaunchedEffect(Unit) { place.bringIntoView() }
    Column(Modifier.bringIntoViewRequester(place), Arrangement.spacedBy(GlimMetrics.space4)) {
        Remark(t("The name of this file doesn't say which application it belongs to. You find the ID next to the application."))
        Field(t("Application ID"), app, onChange, glyph = GlimGlyphs.key, typed = Typed.Code)
    }
}

/** The key is read from its file as it goes out and is not kept. */
@Composable
private fun SetUp(back: () -> Unit, done: suspend (EnableAccess) -> Unit, frame: Frame) {
    val session = App.session
    var app by remember { mutableStateOf("") }
    var key: Picked? by remember { mutableStateOf(null) }
    val busy = rememberBusy()
    val choose = rememberFilePick("*/*") {
        key = it
        app = applicationIn(it.name).orEmpty()
    }
    fun go(file: Picked) = session.run {
        busy.run {
            val text = file.text()
            if (text == null) {
                session.say(t("I can't read this file. Please choose it again."))
                return@run
            }
            session.attempt {
                WIRE.decodeFromJsonElement<EnableAccess>(session.server.ask("PUT", "enable", jsonOf(mapOf("app" to app.trim(), "key" to text, "address" to session.server.origin)) as JsonObject))
            }?.let { done(it) }
        }
    }
    val file = key
    frame(
        FrameParts(
            t("Set up Enable Banking"),
            back = back,
            foot = { ForwardFoot(back, t("Continue"), GlimGlyphs.forward, app.isNotBlank() && file != null, busy.on) { file?.let(::go) } },
        ) {
            Said(t("You only do this once, and then it covers banks all over Europe."))
            Step(1, t("Sign in there"), t("Your email address is enough. Enable Banking sends you a link, so there's no password to think up.")) { ToEnable() }
            Step(2, t("Register an application"), t("Pick Production and let the browser generate the key. The form also asks for the details below. Tap one to copy it, then paste it there.")) {
                Rows {
                    Copied(t("Name|of the application"), "CashCalibur")
                    ReturnAddress()
                    Copied(t("Privacy and terms"), "${session.server.origin}/")
                }
            }
            Step(3, t("Hand over the key file"), t("Your browser saved it when you registered. It's in your downloads and ends in .pem.")) {
                if (file == null) {
                    Btn(t("Choose the key file"), GlimGlyphs.upload, wide = true, onClick = choose)
                } else {
                    ListRow(t("Key file"), sub = file.name, end = { GlimGlyph(GlimGlyphs.check, size = 18.dp, color = GlimTheme.colors.stoneTextSub) }, onClick = choose)
                    if (applicationIn(file.name) == null) ApplicationField(app) { app = it }
                }
            }
        },
    )
}

@Composable
private fun StillMissing(missing: EnableStep.Left, back: () -> Unit, again: () -> Unit, frame: Frame) = frame(
    FrameParts(t("Almost done"), back = back, foot = { ForwardFoot(back, t("Continue"), GlimGlyphs.forward, onForward = again) }) {
        if (missing.accounts) {
            Said(t("Enable Banking doesn't know your accounts yet. On their page, press “Activate by linking accounts” next to your application and sign in at your bank. Do that once for each bank."))
            ToEnable()
        }
        if (missing.address) {
            Note(t("The redirect URL is still missing at Enable Banking. Without it you won't find your way back here from the bank."), tone = GlimNoticeTone.Warn)
            ReturnAddress()
        }
    },
)

private val home: String get() = Locale.getDefault().country.ifEmpty { "DE" }

@Composable
private fun BankChoice(way: Way, banks: List<Listed>?, trouble: String?, again: () -> Unit, setUp: () -> Unit, byFile: (String) -> Unit, frame: Frame, onPick: (Listed) -> Unit) {
    val owner = App.books.data.person.owner
    var find by rememberSaveable { mutableStateOf(way.lookedFor) }
    var country: String? by rememberSaveable { mutableStateOf(null) }
    val hits = remember(banks, find, country) { findBanks(banks.orEmpty(), find, home, country) }
    val countries = remember(banks) { listOf(Option<String?>(null, t("All countries"))) + countriesIn(banks.orEmpty()).map { (code, name) -> Option<String?>(code, name) } }
    val files = fileOnly(find)
    frame(
        FrameParts(
            t("Which bank?"),
            back = way.back,
            list = if (trouble != null || banks == null) null else ({
                items(hits) { bank -> ListRow(bank.name, sub = about(bank, way.bank, country ?: home), tile = { BankTile(bank.name) }) { onPick(bank) } }
                items(files) { FileRow(it, byFile) }
                if (hits.isEmpty() && files.isEmpty()) item { Nothing(t("I can't find this bank. Try a part of its name.")) }
            }),
        ) {
            SearchField(t("Search for a bank"), find, hint = t("Name of your bank")) { find = it }
            if (trouble != null) {
                Nothing(sentence(trouble))
                Btn(t("Try again"), GlimGlyphs.retry, wide = true, onClick = again)
                if (owner) Btn(t("Enter the access details again"), GlimGlyphs.key, wide = true, onClick = setUp)
            } else if (banks == null) {
                Typing()
            } else {
                Select(t("Country"), countries, country) { country = it }
            }
        },
    )
}

private fun about(bank: Listed, renewed: String?, here: String): String? = when {
    bank.connected != null && bank.connected != renewed -> t("already connected")
    else -> BankLimit.of(bank.name)?.short ?: if (bank.country == here) null else countryName(bank.country)
}

/** A bank of which only a file can be read. */
@Composable
internal fun FileRow(limit: BankLimit, byFile: (String) -> Unit) = ListRow(limit.bank, sub = limit.short, tile = { BankTile(limit.bank) }) { byFile(limit.bank) }
