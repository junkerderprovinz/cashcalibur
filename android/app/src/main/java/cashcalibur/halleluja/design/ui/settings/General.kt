package cashcalibur.halleluja.design.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Reply
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.backupSettings
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.ui.AccountTile
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Option
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Select
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.accounts.BankRow
import cashcalibur.halleluja.design.ui.rememberMessages
import cashcalibur.halleluja.design.words.Language
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimEmptyState
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimPictures
import kotlinx.serialization.json.jsonObject

@Composable
internal fun General() {
    val phone = App.phone
    Card(t("Language"), place = 0) {
        val own = listOf(Option<Language?>(null, t("Same as your phone"), GlimGlyphs.phone))
        Select(t("Language"), own + Language.entries.map { Option(it, it.locale.getDisplayLanguage(it.locale)) }, phone.language) { phone.language = it }
    }
    Notifications()
    val backups = App.books.data.backupSettings
    if (backups != null) BackupCard(backups, place = 5)
}

/** What the person wants to hear of. The kinds hold for every device, the first switch for this phone. */
@Composable
private fun Notifications() {
    val session = App.session
    val data = App.books.data
    val messages = rememberMessages()
    Card(t("Notifications"), place = 2) {
        Rows {
            SwitchRow(t("Show on this phone"), messages.on, hint = t("CashCalibur asks your server about once an hour whether there is something new."), tile = { ArtTile("z-glocke") }, onChange = messages.set)
            for ((kind, name, art) in kinds(data)) {
                SwitchRow(name, session.prefs.notify[kind] == true, enabled = messages.on, tile = { ArtTile(art) }) { on ->
                    session.run { session.prefer(jsonOf(mapOf("notify" to session.prefs.notify + (kind to on))).jsonObject) }
                }
            }
        }
    }
}

private fun kinds(data: Reply) = listOfNotNull(
    Triple("low", t("When money gets tight"), "geldbeutel"),
    Triple("limit", t("When a limit is reached"), "rechner"),
    Triple("price", t("When a contract gets more expensive"), "z-diagramm"),
    Triple("access", t("Before bank access expires"), "z-bank"),
    if (data.pot != null) Triple("pot", t("When someone pays for everyone"), "z-hand") else null,
    if (data.ki.on) Triple("review", t("Monthly review by the AI"), "c-ki") else null,
)

@Composable
internal fun Banks() {
    val session = App.session
    val books = App.books
    Card(t("Connected"), place = 0) {
        if (books.data.banks.isEmpty()) {
            GlimEmptyState(t("Nothing connected yet."), Modifier.fillMaxWidth(), art = GlimPictures.emptyConnections, nested = true)
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) { for (bank in books.data.banks) BankRow(bank) }
        }
    }
    val byHand = books.active.filter { books.isMine(it) && it.bank == null }
    if (byHand.isNotEmpty()) {
        Card(t("By hand"), place = 1) {
            Rows { for (a in byHand) ListRow(named(a.name), tile = { AccountTile(a) }, value = money(a.balance)) { session.view.go(Page.Account, a.id) } }
        }
    }
    Btn(t("Add an account"), GlimGlyphs.add, main = true, wide = true) { session.open(Sheet.Connect()) }
}

/** The ways other data comes in and out, apart from the banks. */
@Composable
internal fun Moving() {
    val session = App.session
    Card(t("Moving in"), place = 1) {
        ListRow(t("From another app"), sub = t("Finanzguru, Wallet, YNAB and others"), tile = { ArtTile("g-umzug") }) { session.open(Sheet.Import) }
    }
    Card(t("Transactions"), place = 6) {
        Rows {
            ListRow(t("Import a bank statement"), tile = { ArtTile("dokumente") }, plain = true) { session.open(Sheet.Connect(way = "file")) }
            ListRow(t("For your tax return"), sub = t("List, totals and receipts"), tile = { ArtTile("b-paragraf") }) { session.open(Sheet.Tax) }
        }
    }
}
