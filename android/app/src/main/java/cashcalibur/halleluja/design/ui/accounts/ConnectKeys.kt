package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.logic.Chain
import cashcalibur.halleluja.design.logic.Exchange
import cashcalibur.halleluja.design.logic.Route
import cashcalibur.halleluja.design.logic.bareKey
import cashcalibur.halleluja.design.logic.hasPhrase
import cashcalibur.halleluja.design.logic.hasSecret
import cashcalibur.halleluja.design.logic.hint
import cashcalibur.halleluja.design.logic.isMany
import cashcalibur.halleluja.design.logic.isSecret
import cashcalibur.halleluja.design.logic.rights
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.ForwardFoot
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Nothing
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SearchField
import cashcalibur.halleluja.design.ui.TileChoice
import cashcalibur.halleluja.design.ui.Tiles
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimNoticeTone

/** Every key, token and phrase in here is only remembered while its step is in view. */
@Composable
internal fun ByRoute(route: Route, way: Way, frame: Frame) {
    val session = App.session
    val typed = remember { mutableStateMapOf<String, String>() }
    val busy = rememberBusy()
    val fields = route.fields
    val connect = {
        session.run { busy.run { session.connect(route.id, route.title, fields.associate { it.key to typed.getValue(it.key).trim() }, way.bank) }?.let(way.done) }
        Unit
    }
    val ready = fields.all { !typed[it.key].isNullOrBlank() }
    frame(
        FrameParts(
            t("Connect {name}", "name" to route.title),
            back = way.back,
            foot = { ForwardFoot(way.back, t("Connect"), GlimGlyphs.link, ready, busy.on, connect) },
        ) {
            Said(route.said)
            for (field in fields) {
                Field(field.label, typed[field.key].orEmpty(), { typed[field.key] = it }, glyph = GlimGlyphs.key, typed = if (field.secret) Typed.Secret else Typed.Code)
            }
            route.price?.let { Remark(it) }
        },
    )
}

@Composable
internal fun ByAddress(way: Way, frame: Frame) {
    val session = App.session
    var address by remember { mutableStateOf("") }
    var name by remember { mutableStateOf("") }
    val busy = rememberBusy()
    val chain = Chain.of(address)
    val secret = isSecret(address)
    val connect = {
        session.run {
            val called = name.trim().ifEmpty { "Wallet" }
            busy.run { session.connect("address", checkNotNull(chain).bank, mapOf("address" to address.trim(), "name" to called), null) }?.let { way.done(called) }
        }
        Unit
    }
    frame(
        FrameParts(
            t("Connect a wallet"),
            back = way.back,
            foot = { ForwardFoot(way.back, t("Connect"), GlimGlyphs.link, chain != null && !secret, busy.on, connect) },
        ) {
            Said(t("The public address is enough. It lets the app see the balance, but not spend anything."))
            Field(t("Address or xpub"), address, { address = it }, glyph = GlimGlyphs.link, hint = t("Address or xpub, such as bc1…"), typed = Typed.Code)
            when {
                secret -> Note(t("This looks like your secret key or your recovery words. Don't enter them anywhere, not even here."), tone = GlimNoticeTone.Warn)
                chain != null -> Note(if (isMany(address)) t("{coin} recognised. With the xpub the app finds every address of this wallet.", "coin" to chain.coin) else t("{coin} recognised.", "coin" to chain.coin), tone = GlimNoticeTone.Ok)
                address.isNotBlank() -> Note(t("I don't recognise this address yet. Bitcoin, Ethereum, Solana and Litecoin work."))
            }
            Field(t("Name"), name, { name = it }, hint = t("Name, such as Hardware wallet"))
        },
    )
}

@Composable
internal fun ByExchange(way: Way, first: Exchange?, frame: Frame) {
    var exchange by remember { mutableStateOf(first) }
    val picked = exchange
    if (picked != null) {
        WithKey(picked, way, if (first == null) ({ exchange = null }) else way.back, frame)
        return
    }
    var find by remember { mutableStateOf("") }
    val hits = App.phone.looks.exchanges.filter { it.name.contains(find.trim(), ignoreCase = true) }
    frame(
        FrameParts(t("Which exchange?"), back = way.back) {
            SearchField(t("Search for an exchange"), find, hint = t("Name of your exchange")) { find = it }
            if (hits.isEmpty()) Nothing(t("I can't find this exchange. You can add your coins with the wallet address or by hand."))
            Tiles(hits.map { TileChoice(it, it.name, mark = "exchange-${it.id}") }) { exchange = it }
        },
    )
}

@Composable
private fun WithKey(x: Exchange, way: Way, back: () -> Unit, frame: Frame) {
    val session = App.session
    var key by remember { mutableStateOf("") }
    var secret by remember { mutableStateOf("") }
    var phrase by remember { mutableStateOf("") }
    val busy = rememberBusy()
    val another = App.books.data.banks.any { it.via == x.id && it.name != way.bank }
    val connect = {
        session.run {
            val fields = mapOf("key" to key.trim(), "secret" to bareKey(secret), "passphrase" to phrase.trim(), "name" to "Börsenkonto")
            busy.run { session.connect(x.id, x.name, fields, way.bank) }?.let(way.done)
        }
        Unit
    }
    val ready = key.isNotBlank() && (!x.hasSecret || secret.isNotBlank()) && (!x.hasPhrase || phrase.isNotBlank())
    frame(
        FrameParts(x.name, back = back, foot = { ForwardFoot(back, t("Connect"), GlimGlyphs.link, ready, busy.on, connect) }) {
            val values = arrayOf("exchange" to x.name, "rights" to x.rights)
            Said(
                if (another) t("{exchange} is already connected. For another account, create an API key there and allow it only {rights}. The app can then read, but not trade or withdraw anything.", *values)
                else t("Create an API key at {exchange} and allow it only {rights}. The app can then read, but not trade or withdraw anything.", *values),
            )
            Field(t("API key"), key, { key = it }, glyph = GlimGlyphs.key, typed = Typed.Code)
            if (x.hasSecret) Field(t("API secret"), secret, { secret = it }, glyph = GlimGlyphs.key, typed = Typed.Secret)
            if (x.hasPhrase) Field(t("Passphrase"), phrase, { phrase = it }, glyph = GlimGlyphs.key, typed = Typed.Secret)
            x.hint?.let { Remark(it) }
        },
    )
}
