package cashcalibur.halleluja.design.ui.contracts

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.contractsInOrder
import cashcalibur.halleluja.design.logic.contractsPerMonth
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.placeFor
import cashcalibur.halleluja.design.logic.priceLine
import cashcalibur.halleluja.design.logic.spottedLine
import cashcalibur.halleluja.design.logic.whenLine
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Hero
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimButtonRow
import io.github.junkerderprovinz.glimstone.GlimEmptyState
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimPictures
import kotlin.math.roundToLong

@Composable
fun ContractsPage() = Paged {
    val session = App.session
    val books = App.books
    val contracts = remember(books) { books.contractsInOrder }
    val sum = remember(books) { books.contractsPerMonth }
    Hero(t("Contracts per month"), money(sum.roundToLong())) { Said(t("{sum} a year", "sum" to euros((sum * 12).roundToLong())), align = TextAlign.Center) }
    books.data.candidates.firstOrNull()?.let { Spotted(it) }
    Card(t("Up next"), place = 0) {
        if (contracts.isEmpty()) {
            GlimEmptyState(t("No contracts yet."), art = GlimPictures.emptyProtocol, nested = true)
        } else {
            Rows {
                for (c in contracts) {
                    ListRow(c.name, sub = books.whenLine(c), value = money(c.amount), under = books.priceLine(c), tile = { PlaceTile(c) }) { session.open(Sheet.ContractCard(c.id!!)) }
                }
            }
        }
    }
}

@Composable
private fun PlaceTile(c: Contract) = App.books.placeFor(c).let { CategoryTile(it.category, it.sub) }

@Composable
private fun Spotted(c: Contract) {
    val session = App.session
    val busy = rememberBusy()
    val name = c.name
    fun decide(take: Boolean) = session.run {
        busy.run {
            if (session.tell(command(if (take) "takeCandidate" else "declineCandidate", "name" to name))) {
                session.sayDone(if (take) t("{name} is now among your contracts.", "name" to name) else t("Good, this stays a normal transaction."))
            }
        }
    }
    Card(t("Newly spotted"), place = 2) {
        ListRow(name, sub = spottedLine(c), value = money(c.amount), tile = { PlaceTile(c) })
        GlimButtonRow(Modifier.padding(top = GlimMetrics.space8)) {
            Btn(t("Not a contract"), GlimGlyphs.close, enabled = !busy.on) { decide(false) }
            Btn(t("It's a contract"), GlimGlyphs.check, main = true, enabled = !busy.on) { decide(true) }
        }
    }
}
