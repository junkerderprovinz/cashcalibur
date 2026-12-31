package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.logic.brought
import cashcalibur.halleluja.design.logic.fresh
import cashcalibur.halleluja.design.logic.given
import cashcalibur.halleluja.design.logic.joining
import cashcalibur.halleluja.design.logic.left
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.others
import cashcalibur.halleluja.design.logic.turnFor
import cashcalibur.halleluja.design.ui.AccountTile
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Fact
import cashcalibur.halleluja.design.ui.Facts
import cashcalibur.halleluja.design.ui.ForwardFoot
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.Seers
import cashcalibur.halleluja.design.ui.people.turnFor
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.seeing
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs

/** The account [a] of a bank and what the person keeps by hand that it could be. With [apart] it can still stay on its own. */
@Composable
internal fun ColumnScope.OwnPick(a: Account, own: List<Account>, picked: Account?, apart: Boolean, onPick: (String?) -> Unit) {
    val books = App.books
    Facts(listOfNotNull(a.bank?.let { Fact(t("Bank"), named(it)) }, Fact(t("Account"), named(a.name)), Fact(t("Balance"), money(books.worthOf(a)))))
    Said(t("Do you already keep it here? Then tap it. Your old transactions stay and are matched with those from the bank."))
    Rows {
        if (apart) ListRow(t("A new account"), tile = { NewTile() }, plain = true, picked = picked == null) { onPick(null) }
        for (mine in own) ListRow(named(mine.name), value = money(books.worthOf(mine)), tile = { AccountTile(mine) }, plain = true, picked = mine.id == picked?.id) { onPick(mine.id) }
    }
}

/**
 * What a [bank] has brought, once it is there. Null until then, and [nothing] runs where the bank has no more to bring.
 */
@Composable
private fun onceThere(bank: String, found: List<Account>, nothing: () -> Unit): List<Account>? {
    val loading = App.books.data.banks.find { it.name == bank }?.loading == true
    var there by remember { mutableStateOf(found.ifEmpty { null }) }
    var over by remember { mutableStateOf(found.isNotEmpty()) }
    LaunchedEffect(found.isEmpty(), loading) {
        if (over || (found.isEmpty() && loading)) return@LaunchedEffect
        over = true
        if (found.isEmpty()) nothing() else there = found
    }
    return there
}

@Composable
private fun Waiting(bank: String, frame: Frame) = frame(FrameParts(named(bank)) { AskingBank() })

/** Asks who else sees what has just come. */
@Composable
internal fun WhoSees(name: String, since: Long, done: () -> Unit, frame: Frame) {
    val session = App.session
    val books = App.books
    val list = books.fresh(since)
    if (onceThere(name, list, done) == null || list.isEmpty()) {
        Waiting(name, frame)
        return
    }
    val everywhere = books.others.map { it.id }.filter { id -> list.all { id in it.given } }
    frame(
        FrameParts(t("Share|an account"), seeing(), foot = { Btn(t("Done"), GlimGlyphs.check, main = true, onClick = done) }) {
            Said(
                if (list.size == 1) t("Who else should see {name}?", "name" to named(list[0].name))
                else t("Who else should see the {n} accounts from {bank}? You can change it for each account later.", "n" to list.size, "bank" to named(name)),
            )
            Seers(everywhere, list) { person -> session.run { session.turnFor(list.map { it.id }, person) } }
        },
    )
}

/**
 * Asks for every account a bank has brought since then which one of the person's own it is. Nothing is joined before
 * the end, so whoever leaves half way keeps them apart.
 */
@Composable
internal fun WhichAccount(bank: String, since: Long, done: () -> Unit, frame: Frame) {
    val session = App.session
    val books = App.books
    val asked = onceThere(bank, books.brought(since), done)
    if (asked == null) {
        Waiting(bank, frame)
        return
    }
    var at by remember { mutableIntStateOf(0) }
    var picks by remember { mutableStateOf(emptyMap<String, String?>()) }
    val busy = rememberBusy()
    fun free(a: Account) = books.left(a, asked, picks)
    fun picked(a: Account) = free(a).find { it.id == picks[a.id] }
    val a = asked[at]
    val next = asked.indices.find { it > at && free(asked[it]).isNotEmpty() }
    val before = asked.indices.findLast { it < at && free(asked[it]).isNotEmpty() }
    val finish: () -> Unit = {
        val joins = asked.flatMap { one -> picked(one)?.let { joining(one, it, books.data.prefs) }.orEmpty() }
        session.run { if (joins.isEmpty() || busy.run { session.attempt { session.access.confirmed { session.actAll(joins) } } } != null) done() }
    }
    val go = { if (next == null) finish() else at = next }
    val label = if (next == null) t("Done") else t("Continue")
    val glyph = if (next == null) GlimGlyphs.check else GlimGlyphs.forward
    val back: (() -> Unit)? = before?.let { { at = it } }
    frame(
        FrameParts(
            t("Which account is this?"),
            at = a.id,
            back = back,
            foot = { if (back == null) Btn(label, glyph, main = true, busy = busy.on, onClick = go) else ForwardFoot(back, label, glyph, busy = busy.on, onForward = go) },
        ) { OwnPick(a, free(a), picked(a), apart = true) { if (!busy.on) picks = picks + (a.id to it) } },
    )
}
