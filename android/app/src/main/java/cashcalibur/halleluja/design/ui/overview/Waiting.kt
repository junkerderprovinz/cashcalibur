package cashcalibur.halleluja.design.ui.overview

import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Idea
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Filter
import cashcalibur.halleluja.design.logic.NO_CATEGORY
import cashcalibur.halleluja.design.logic.Place
import cashcalibur.halleluja.design.logic.endLine
import cashcalibur.halleluja.design.logic.ending
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.place
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.unclear
import cashcalibur.halleluja.design.logic.unsorted
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.BookingRow
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.IconBtn
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Tile
import cashcalibur.halleluja.design.ui.bookings.CrossingAsk
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import kotlinx.serialization.json.encodeToJsonElement

/** More of one kind than this share a single row. */
private const val FEW = 3

/** Everything that waits for an answer. */
@Composable
internal fun WaitingCard() = Card(t("Waiting for you"), place = 2) {
    Rows {
        Offers()
        Unsorted()
        Refunds()
        for (crossing in App.books.unclear.take(FEW)) CrossingAsk(crossing)
        Candidates()
        Warranties()
        Endings()
    }
}

@Composable
private fun Offers() {
    val session = App.session
    val offers = App.books.data.offers
    val tile = @Composable { Tile(GlimGlyphs.accounts) }
    if (offers.size > FEW) {
        ListRow(t("{n} accounts shared with you", "n" to offers.size), sub = t("Would you like to see them?"), tile = tile) { session.open(Sheet.OfferCard(offers.first().account)) }
    } else {
        for (offer in offers) ListRow(offer.name, sub = t("Would you like to see this account?"), tile = tile) { session.open(Sheet.OfferCard(offer.account)) }
    }
}

@Composable
private fun Unsorted() {
    val session = App.session
    val books = App.books
    val loose = books.unsorted
    if (loose.size > FEW) {
        ListRow(plural(loose.size, "{n} transactions without a category", "{n} transactions without a category"), tile = { CategoryTile(null) }) { session.showAll(Filter(category = NO_CATEGORY)) }
        val ideas = books.suggested.sumOf { it.ids.size }
        if (ideas > 0) ListRow(plural(ideas, "1 suggestion from your AI", "{n} suggestions from your AI"), sub = t("Would you like to use them?"), tile = { ArtTile("c-ki") }) { session.open(Sheet.Suggestions) }
        return
    }
    for (b in loose) {
        val idea = books.ideaOf(b)
        if (idea == null) {
            BookingRow(b)
        } else {
            ListRow(b.name, sub = t("Does this belong to {category}?", "category" to named(idea.sub ?: idea.category)), tile = { CategoryTile(idea.category, idea.sub) }, end = {
                Btn(t("Yes"), GlimGlyphs.check) { session.sort(b, idea) }
            })
        }
    }
}

/** Sorts a booking as the assistant suggests, and everything else of its name along with it. */
private fun Session.sort(b: Booking, idea: Idea) {
    val place = Place(idea.category, idea.sub)
    val others = books.alike(b).any { it.id != b.id && it.place != place }
    run {
        if (tell(command("sort", "id" to b.id, "place" to WIRE.encodeToJsonElement(place), "always" to true))) {
            val values = arrayOf("name" to nameOf(b), "place" to named(idea.sub ?: idea.category))
            sayDone(if (others) t("{name} now counts towards {place}, earlier ones too.", *values) else t("{name} now counts towards {place}.", *values))
        }
    }
}

@Composable
private fun Refunds() {
    val session = App.session
    for ((b, purchase) in App.books.refundIdeas) {
        ListRow(b.name, sub = t("{sum} back for {day}?", "sum" to money(b.amount), "day" to shortDay(purchase.day)), tile = { ArtTile("tausch") }, end = {
            Row(verticalAlignment = Alignment.CenterVertically) {
                IconBtn(t("No"), GlimGlyphs.close, size = 14.dp) { session.run { session.tell(command("unlinkRefund", "id" to b.id)) } }
                Btn(t("Yes"), GlimGlyphs.check) {
                    session.run {
                        if (session.tell(command("linkRefund", "id" to b.id, "to" to purchase.id))) session.sayDone(t("{amount} from {shop} counts as a refund.", "amount" to money(b.amount), "shop" to purchase.name))
                    }
                }
            }
        })
    }
}

@Composable
private fun Candidates() {
    val session = App.session
    val books = App.books
    val candidates = books.data.candidates
    if (candidates.size > FEW) {
        ListRow(t("{n} possible contracts", "n" to candidates.size), tile = { ArtTile("y-vertrag") }) { session.view.go(Page.Contracts) }
        return
    }
    for (c in candidates) {
        val (category, sub) = books.placeOf(c)
        ListRow(c.name, sub = t("Is this a contract?"), tile = { CategoryTile(category, sub) }) { session.view.go(Page.Contracts) }
    }
}

@Composable
private fun Warranties() {
    val session = App.session
    val last = App.books.lastChances
    if (last.size > FEW) {
        ListRow(t("{n} warranties run out soon", "n" to last.size), tile = { ArtTile("beleg") }) { session.showAll(Filter(guarantee = true)) }
        return
    }
    for (b in last) {
        ListRow(nameOf(b), sub = t("Warranty only until {day}", "day" to shortDay(b.guarantee.orEmpty())), tile = { ArtTile("beleg") }) { session.open(Sheet.BookingCard(b.id)) }
    }
}

@Composable
private fun Endings() {
    val session = App.session
    val books = App.books
    for (bank in books.ending) {
        ListRow(bank.name, sub = books.endLine(bank), tile = { ArtTile("z-bank") }, end = {
            Btn(t("Renew"), GlimGlyphs.retry) { session.open(Sheet.Connect(way = bank.via, bank = bank.name)) }
        })
    }
}
