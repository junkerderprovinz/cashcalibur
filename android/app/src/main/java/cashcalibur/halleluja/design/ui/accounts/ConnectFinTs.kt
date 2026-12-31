package cashcalibur.halleluja.design.ui.accounts

import android.net.Uri
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.data.FinTsBank
import cashcalibur.halleluja.design.data.FinTsBanks
import cashcalibur.halleluja.design.data.FinTsSignIn
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.signInAgain
import cashcalibur.halleluja.design.data.signInAt
import cashcalibur.halleluja.design.logic.fileOnly
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.BankTile
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.ForwardFoot
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Nothing
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SearchField
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.Typing
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.sentence
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import kotlinx.coroutines.delay
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.decodeFromJsonElement

private sealed interface FinTsStep {
    data object Wait : FinTsStep
    data object SetUp : FinTsStep
    data object Banks : FinTsStep
    data object Again : FinTsStep
    data class New(val bank: FinTsBank) : FinTsStep
}

private suspend fun Session.search(find: String): FinTsBanks? =
    attempt { WIRE.decodeFromJsonElement(server.ask("GET", "fints?find=${Uri.encode(find)}")) }

/** Speaks to the bank itself. Every app needs a registration number for that. */
@Composable
internal fun ByFinTs(way: Way, byFile: (String) -> Unit, frame: Frame) {
    val session = App.session
    val again = way.bank
    val trouble = remember { session.books.data.banks.find { it.name == again }?.trouble.orEmpty() }
    // Without its access a bank has to be picked again.
    val lost = again == null || trouble == "access_missing"
    var at: FinTsStep by remember { mutableStateOf(if (lost) FinTsStep.Wait else if (trouble.startsWith("product_")) FinTsStep.SetUp else FinTsStep.Again) }
    if (lost) {
        LaunchedEffect(Unit) {
            val about = session.search("")
            if (about == null) way.back() else at = if (about.product) FinTsStep.Banks else FinTsStep.SetUp
        }
    }
    when (val now = at) {
        FinTsStep.Wait -> frame(FrameParts("FinTS", back = way.back) { Typing() })
        FinTsStep.SetUp ->
            if (App.books.data.person.owner) SetUp(way.back, { at = if (lost) FinTsStep.Banks else FinTsStep.Again }, frame)
            else OwnersPart("FinTS", t("The registration number for FinTS is still missing here. It's best to ask whoever set up CashCalibur. After that you can connect your bank."), way.back, frame)
        FinTsStep.Banks -> BankSearch(way, byFile, frame) { at = FinTsStep.New(it) }
        FinTsStep.Again -> SignInStep(checkNotNull(again), null, way.back, way.done, { at = FinTsStep.SetUp }, frame)
        is FinTsStep.New -> SignInStep(now.bank.name, now.bank, { at = FinTsStep.Banks }, way.done, { at = FinTsStep.SetUp }, frame)
    }
}

@Composable
private fun SetUp(back: () -> Unit, done: () -> Unit, frame: Frame) {
    val session = App.session
    var number by remember { mutableStateOf("") }
    val busy = rememberBusy()
    val go: () -> Unit = {
        session.run { if (busy.run { session.attempt { session.send("fints", jsonOf(mapOf("product" to number.trim())) as JsonObject, "PUT") } } != null) done() }
    }
    frame(
        FrameParts(t("Set up FinTS"), back = back, foot = { ForwardFoot(back, t("Continue"), GlimGlyphs.forward, number.isNotBlank(), busy.on, go) }) {
            Said(t("With FinTS the app gets your transactions straight from the bank. You only need to get a registration number once, and it then works for every bank. It's free on fints.org."))
            Field(t("Registration number"), number, { number = it }, glyph = GlimGlyphs.key, typed = Typed.Code)
        },
    )
}

private const val TYPING = 250L

@Composable
private fun BankSearch(way: Way, byFile: (String) -> Unit, frame: Frame, onPick: (FinTsBank) -> Unit) {
    val session = App.session
    val connected = App.books.data.banks.map { it.name }
    var find by rememberSaveable { mutableStateOf(way.lookedFor) }
    var banks by remember { mutableStateOf(emptyList<FinTsBank>()) }
    var searched by remember { mutableStateOf(false) }
    LaunchedEffect(find) {
        delay(TYPING)
        banks = if (find.isBlank()) emptyList() else (session.search(find) ?: return@LaunchedEffect).banks
        searched = find.isNotBlank()
    }
    val files = if (find.isBlank()) emptyList() else fileOnly(find)
    frame(
        FrameParts(
            t("Which bank?"),
            back = way.back,
            list = {
                items(banks) { bank -> ListRow(bank.name, sub = if (bank.name != way.bank && bank.name in connected) t("already connected") else bank.city, tile = { BankTile(bank.name) }) { onPick(bank) } }
                items(files) { FileRow(it, byFile) }
                if (find.isBlank()) item { Nothing(t("Type the name, the town or the bank code.")) }
                else if (searched && banks.isEmpty() && files.isEmpty()) item { Nothing(t("I can't find this bank. Try a part of its name.")) }
            },
        ) { SearchField(t("Search for a bank"), find, hint = t("Name of your bank")) { find = it } },
    )
}

/** Until a new PIN is typed the server does not use the old one again. */
private val NEW_PIN = setOf("pin_wrong", "access_locked")

/** Signs in at a [bank] that is new, or at the one that is here as [name] and still knows its login, and mostly its PIN too. */
@Composable
private fun SignInStep(name: String, bank: FinTsBank?, leave: () -> Unit, done: (String) -> Unit, setUp: () -> Unit, frame: Frame) {
    val session = App.session
    var login by remember { mutableStateOf("") }
    var pin by remember { mutableStateOf("") }
    var address by remember { mutableStateOf("") }
    val busy = rememberBusy()
    val signIn = remember {
        FinTsSignIn(session, done) { code ->
            if (code == "pin_wrong") pin = ""
            if (code.startsWith("product_")) setUp()
            session.say(sentence(code))
        }
    }
    DisposableEffect(Unit) { onDispose(signIn::stop) }
    val question = signIn.question
    if (question != null) {
        Asked(name, question, signIn::stop, { session.run { signIn.answer(it) } }, frame)
        return
    }
    val asksAddress = bank?.address == false
    val knowsPin = bank == null && App.books.data.banks.find { it.name == name }?.trouble !in NEW_PIN
    val ready = (pin.isNotEmpty() || knowsPin) && (bank == null || login.isNotBlank()) && (!asksAddress || address.isNotBlank())
    val go: () -> Unit = { session.run { busy.run { signIn.start(if (bank == null) signInAgain(name, pin) else signInAt(bank, login, pin, address)) } } }
    frame(
        FrameParts(name, back = leave, foot = { ForwardFoot(leave, t("Sign in"), GlimGlyphs.signIn, ready, busy.on, go) }) {
            Said(t("Use the same details as for online banking. They stay encrypted on your server."))
            if (bank != null) Field(t("Login name"), login, { login = it }, glyph = GlimGlyphs.accounts, typed = Typed.Code)
            Field("PIN", pin, { pin = it }, glyph = GlimGlyphs.key, hint = if (knowsPin) t("PIN, if it is new") else "PIN", typed = Typed.Secret)
            if (asksAddress) Field(t("FinTS address"), address, { address = it }, glyph = GlimGlyphs.server, hint = t("FinTS address of the bank, such as https://…"), typed = Typed.Address)
            if (bank != null) HandHint()
        },
    )
}
