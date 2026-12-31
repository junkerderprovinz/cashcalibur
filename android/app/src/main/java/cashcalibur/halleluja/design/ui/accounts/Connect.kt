package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.data.Landed
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.logic.Route
import cashcalibur.halleluja.design.logic.brought
import cashcalibur.halleluja.design.logic.byHand
import cashcalibur.halleluja.design.logic.fresh
import cashcalibur.halleluja.design.logic.isLost
import cashcalibur.halleluja.design.logic.newest
import cashcalibur.halleluja.design.logic.others
import cashcalibur.halleluja.design.logic.plainName
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.TileChoice
import cashcalibur.halleluja.design.ui.Tiles
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive

/** Draws a step of something that is asked in several. */
internal typealias Frame = @Composable (FrameParts) -> Unit

/** What the steps of a connection need to know. [bank] is one that is here already and asks for its access again. */
internal class Way(val bank: String?, val back: () -> Unit, val done: (String) -> Unit) {
    /** The name to look a bank up by. */
    val lookedFor: String get() = plainName(bank.orEmpty())
}

/** Where the steps are: at a [way], with the [file] of a bank that hands out nothing else, or at the questions about the bank [name]. */
private data class At(val way: String? = null, val file: String = "", val name: String? = null, val sharing: Boolean = false)

private fun Session.sayConnected(name: String) = say(t("{name} is connected.", "name" to named(name)))

/** Closes the window, says that the bank [name] is connected and goes to the accounts. */
fun Session.connected(name: String) {
    close()
    sayConnected(name)
    view.go(Page.Accounts)
}

@Composable
fun ConnectWindow(way: String?, bank: String?, landed: Landed?) {
    val session = App.session
    ConnectSteps(way, bank, landed, session::connected) { SheetFrame(it) }
}

/**
 * The way to a bank, step by step. Each step is drawn by [frame], since the first start shows it as a page. With a
 * [bank] it renews the access of one that is here, and with [landed] it goes on where the bank has sent somebody back.
 */
@Composable
fun ConnectSteps(way: String?, bank: String?, landed: Landed?, onDone: (String) -> Unit, frame: @Composable (FrameParts) -> Unit) {
    val session = App.session
    var at by remember { mutableStateOf(At(way, name = landed?.bank, sharing = session.books.byHand.isEmpty())) }
    val since = rememberSaveable { landed?.known ?: session.books.newest }
    val finish by rememberUpdatedState(onDone)
    val asking = remember { Asking() }
    DisposableEffect(Unit) {
        onDispose {
            asking.gone = true
            asking.about?.let(session::sayConnected)
        }
    }
    val name = at.name
    if (name != null) {
        asking.about = name
        val done = {
            asking.about = null
            finish(name)
        }
        if (at.sharing) WhoSees(name, since, done, frame)
        else WhichAccount(name, since, { if (session.books.others.isEmpty()) done() else at = At(name = name, sharing = true) }, frame)
        return
    }
    fun arrived(connected: String) {
        val books = session.books
        when {
            asking.gone -> session.sayConnected(connected)
            books.brought(since).isNotEmpty() -> at = At(name = connected)
            books.others.isNotEmpty() && books.fresh(since).isNotEmpty() -> at = At(name = connected, sharing = true)
            else -> finish(connected)
        }
    }
    val steps = remember { Way(bank, { if (bank == null) at = At() else session.close() }, ::arrived) }
    val byFile = { file: String -> at = At("file", file) }
    val route = Route.of(at.way)
    when {
        route != null -> ByRoute(route, steps, frame)
        at.way == null -> frame(FrameParts(t("Add an account")) { Ways { at = At(it) } })
        at.way == "enable" -> {
            val lost = remember { session.books.data.banks.find { it.name == bank }?.isLost == true }
            if (bank != null && !lost) RenewEnable(bank, steps, frame) else ByEnable(steps, byFile, frame)
        }
        at.way == "fints" -> ByFinTs(steps, byFile, frame)
        at.way == "wallet" -> ByAddress(steps, frame)
        at.way == "file" -> ByFile(steps, at.file, frame)
        at.way == "hand" -> ByHand(Way(null, steps.back) { if (asking.gone) session.sayConnected(it) else finish(it) }, frame)
        else -> ByExchange(steps, App.phone.looks.exchanges.find { it.id == at.way }, frame)
    }
}

/** Whether the steps have been closed, and the bank there were still questions [about]. Either way somebody is told that it is connected. */
private class Asking {
    var gone = false
    var about: String? = null
}

@Composable
private fun Ways(onPick: (String) -> Unit) {
    val fetches = t("Fetches transactions itself")
    val lands = t("More countries")
    val coins = t("Crypto")
    val alone = t("Without a connection")
    val items = listOf(TileChoice("enable", "Enable Banking", fetches, "way-enable"), TileChoice("fints", "FinTS", fetches, "way-fints")) +
        Route.entries.map { TileChoice(it.id, it.title, lands, "way-${it.id}") } +
        listOf(
            TileChoice("wallet", "Wallet", coins, "coin-btc"),
            TileChoice("exchange", t("Exchange"), coins, glyph = Glyphs.trend),
            TileChoice("file", t("Bank statement"), alone, glyph = GlimGlyphs.fileSheet),
            TileChoice("hand", t("By hand"), alone, glyph = GlimGlyphs.pencil),
        )
    Tiles(items, groups = listOf(fetches, lands, coins, alone), onPick = onPick)
}

/** Stands in the place of a setup that is the owner's to do, and [said] tells what is missing. */
@Composable
internal fun OwnersPart(title: String, said: String, back: () -> Unit, frame: Frame) = frame(FrameParts(title, back = back, foot = { BackBtn(back) }) { Said(said) })

@Composable
internal fun ColumnScope.HandHint() {
    if (App.books.byHand.isNotEmpty()) Note(t("Do you already keep this account here by hand? You can pick it after connecting, so you won't have it twice."))
}

/** Connects a bank by the keys in [fields] and returns the name it has got here. With [again] it renews the access of the bank with that name. */
internal suspend fun Session.connect(way: String, name: String, fields: Map<String, String>, again: String?): String? = attempt {
    send("banks", jsonOf(mapOf("way" to way, "name" to (again ?: name), "renew" to (again != null), "fields" to fields)) as JsonObject).jsonPrimitive.content
}
