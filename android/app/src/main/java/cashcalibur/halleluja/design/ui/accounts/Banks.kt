package cashcalibur.halleluja.design.ui.accounts

import android.net.Uri
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Bank
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.BankLooks
import cashcalibur.halleluja.design.logic.farDay
import cashcalibur.halleluja.design.logic.fetched
import cashcalibur.halleluja.design.logic.isCut
import cashcalibur.halleluja.design.logic.mayRenew
import cashcalibur.halleluja.design.logic.soon
import cashcalibur.halleluja.design.logic.statusOf
import cashcalibur.halleluja.design.logic.viaOf
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.BankMark
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.ConnectionRow
import cashcalibur.halleluja.design.ui.Drop
import cashcalibur.halleluja.design.ui.Fact
import cashcalibur.halleluja.design.ui.Facts
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.Health
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.Shut
import cashcalibur.halleluja.design.ui.colourOf
import cashcalibur.halleluja.design.ui.markOf
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberTrial
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.sentence
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMark
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimTheme

/** Fetches what is new at a [bank] and says how it went. A bank can deliver a part and still be in trouble. */
private suspend fun Session.fetchNow(bank: String): Boolean = attempt {
    send("banks/${Uri.encode(bank)}/fetch")
    val now = books.data.banks.find { it.name == bank }
    now?.trouble?.let { throw Refused(it) }
    say(if (now?.loading == true) t("Older transactions are still coming in, that can take a few minutes.") else t("Everything is up to date."))
} != null

/** Ends the connection to a bank. Tells whether it went through. */
private suspend fun Session.cut(bank: Bank): Boolean = tell(command("dropBank", "name" to bank.name)).also {
    if (it) say(t("{bank} is disconnected. The transactions stay here.", "bank" to named(bank.name)))
}

/** The key of the mark a bank shows: that of an exchange, or of the way it comes in where the bank has none itself. */
private fun BankLooks.brandOf(bank: Bank): String? {
    val exchange = exchanges.find { it.name == bank.name }
    return listOfNotNull(exchange?.let { "exchange-${it.id}" }, lookOf(bank.name).mark, "way-${bank.via}").find { it in brands }
}

@Composable
fun BankRow(bank: Bank) {
    val session = App.session
    val books = App.books
    val looks = App.phone.looks
    val trial = rememberTrial()
    val soon = soon(bank)
    val health = if (bank.isCut) Health.Cut else if (soon != null || bank.trouble != null) Health.Soon else Health.Connected
    val key = looks.brandOf(bank)
    val brand = looks.brands[key]
    val look = looks.lookOf(bank.name)
    ConnectionRow(
        named(bank.name),
        books.statusOf(bank),
        trial,
        if (trial.good == true) t("All good") else t("Update"),
        GlimGlyphs.refresh,
        { session.run { trial.run { session.fetchNow(bank.name) } } },
        t("Details"),
        { session.open(Sheet.BankCard(bank.name)) },
        { session.run { session.cut(bank) } },
        health = health,
        state = if (health != Health.Soon) health.label else soon ?: t("Not working"),
        ground = if (key != null && key == look.mark) colourOf(look.ground) else if (brand != null) colourOf(brand.tile) else GlimTheme.colors.accent,
    ) {
        when {
            key != null && key == look.mark -> BankMark(look, key, Modifier.size(36.dp))
            key != null && brand != null -> GlimMark(remember(key) { markOf(key, brand) }, Modifier.size(36.dp), lit = true)
            else -> GlimGlyph(if (bank.via == "enable") Glyphs.bank else if (bank.via == "fints") GlimGlyphs.link else GlimGlyphs.bitcoin, size = 32.dp, color = GlimTheme.colors.accentContrast)
        }
    }
}

@Composable
fun BankWindow(id: String) {
    val session = App.session
    val books = App.books
    val bank = lasting(books.data.banks.find { it.name == id }) ?: return
    val busy = rememberBusy()
    SheetFrame(
        named(bank.name),
        foot = {
            Drop(t("Disconnect"), t("Really disconnect?"), !busy.on, GlimGlyphs.unlink) { session.run { if (busy.run { session.cut(bank) }) session.close() } }
            Shut()
            Btn(t("Update"), GlimGlyphs.refresh, busy = busy.on) { session.run { busy.run { session.fetchNow(bank.name) } } }
        },
    ) {
        Facts(
            listOfNotNull(
                Fact(t("Last update"), fetched(bank)),
                Fact(t("Connected via"), viaOf(bank, alone = true)),
                bank.until?.let { Fact(t("Access allowed until"), farDay(it)) },
                Fact(t("Accounts"), books.accountsAt(bank.name).joinToString(", ") { named(it.name) }),
            ),
        )
        bank.trouble?.let { Note(sentence(it), tone = GlimNoticeTone.Warn) }
        if (bank.loading) Note(t("Older transactions are still coming in. That can take a while."))
        if (mayRenew(bank)) Btn(t("Renew access"), GlimGlyphs.retry, main = true, wide = true) { session.open(Sheet.Connect(bank.via, bank.name)) }
    }
}
