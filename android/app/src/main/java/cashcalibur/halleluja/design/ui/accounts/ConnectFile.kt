package cashcalibur.halleluja.design.ui.accounts

import android.net.Uri
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.logic.Role
import cashcalibur.halleluja.design.logic.Statement
import cashcalibur.halleluja.design.logic.contents
import cashcalibur.halleluja.design.logic.destination
import cashcalibur.halleluja.design.logic.heldBy
import cashcalibur.halleluja.design.logic.inOrder
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.takers
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.ui.AccountTile
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.ForwardFoot
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Picked
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberFilePick
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.sentence
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.decodeFromJsonElement

/** What the server takes. It hangs up on more, and the app would then not learn why. */
private const val LARGEST = 20L shl 20

@Serializable
private class Imported(val account: String)

/** Reads the statement of a [bank], or of any where that is empty, into an account that is here or a new one. */
@Composable
internal fun ByFile(way: Way, bank: String, frame: Frame) {
    val session = App.session
    val books = App.books
    var file: Picked? by remember { mutableStateOf(null) }
    var seen: Statement? by remember { mutableStateOf(null) }
    var columns by remember { mutableStateOf("") }
    var name by remember { mutableStateOf(bank) }
    var chosen: String? by remember { mutableStateOf(null) }
    val busy = rememberBusy()
    fun pick(a: Account?) {
        chosen = a?.id
        name = a?.let { named(it.name) } ?: bank
    }
    fun look(picked: Picked) = session.run {
        busy.run {
            val path = if (columns.isEmpty()) "import/look" else "import/look?columns=$columns"
            val found = session.attempt { WIRE.decodeFromJsonElement<Statement>(session.server.upload("POST", path, picked.body, picked.mark)) } ?: return@run
            file = picked
            seen = found
            pick(session.books.account(found.account))
        }
    }
    val choose = rememberFilePick("*/*") {
        if (it.size > LARGEST) {
            session.say(sentence("file_too_large"))
        } else {
            columns = ""
            look(it)
        }
    }
    val (kind, target) = books.destination(name.trim(), chosen)
    fun take(picked: Picked) = session.run {
        busy.run {
            val path = "import?$kind=${Uri.encode(target)}" + if (columns.isEmpty()) "" else "&columns=${Uri.encode(columns)}"
            val done = session.attempt { WIRE.decodeFromJsonElement<Imported>(session.server.upload("POST", path, picked.body, picked.mark)) } ?: return@run
            session.sync()
            // The IBAN in the file decides, whatever name was typed.
            way.done(session.books.account(done.account)?.name ?: name.trim())
        }
    }
    val picked = file
    val unclear = seen?.unclear
    if (picked != null && unclear != null) {
        val back = {
            file = null
            seen = null
        }
        AskColumns(unclear, listOf(Role.Day, Role.Amount, Role.Name, Role.Purpose), busy.on, back, frame) {
            columns = inOrder(it)
            look(picked)
        }
        return
    }
    frame(
        FrameParts(
            t("Import a bank statement"),
            back = way.back,
            foot = { ForwardFoot(way.back, t("Import|a statement"), GlimGlyphs.importGlyph, picked != null && name.isNotBlank(), busy.on) { picked?.let(::take) } },
        ) {
            Said(t("This works with every bank, even one that isn't listed: as CSV, OFX, QIF, MT940 or CAMT. Anything already here won't be added twice."))
            if (picked != null) seen?.let { Said(contents(it)) }
            Btn(picked?.name ?: t("Choose a file"), if (picked == null) GlimGlyphs.upload else GlimGlyphs.check, wide = true, enabled = !busy.on, onClick = choose)
            if (picked != null) {
                Field(
                    t("Name of the account"),
                    name,
                    {
                        chosen = null
                        name = it
                    },
                    typed = Typed.Name,
                )
                if (books.takers.isNotEmpty()) {
                    Remark(t("Or tap an account that is already here."))
                    Takers(kind == "account", target, ::pick)
                }
            }
        },
    )
}

/** The accounts that can take bookings, with the one lit whose id is [target] where that [isHere]. */
@Composable
internal fun Takers(isHere: Boolean, target: String?, onPick: (Account) -> Unit) {
    val books = App.books
    Rows {
        for (a in books.takers) {
            ListRow(named(a.name), sub = books.heldBy(a), value = money(books.worthOf(a)), tile = { AccountTile(a) }, plain = true, picked = isHere && a.id == target) { onPick(a) }
        }
    }
}
