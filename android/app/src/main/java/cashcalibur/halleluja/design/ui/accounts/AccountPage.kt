package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Books
import cashcalibur.halleluja.design.logic.CRYPTO
import cashcalibur.halleluja.design.logic.Listing
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.ahead
import cashcalibur.halleluja.design.logic.balanceFrom
import cashcalibur.halleluja.design.logic.cents
import cashcalibur.halleluja.design.logic.coins
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.heldBy
import cashcalibur.halleluja.design.logic.largeIn
import cashcalibur.halleluja.design.logic.later
import cashcalibur.halleluja.design.logic.longDay
import cashcalibur.halleluja.design.logic.looksAhead
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.monthOn
import cashcalibur.halleluja.design.logic.price
import cashcalibur.halleluja.design.logic.purseOf
import cashcalibur.halleluja.design.logic.relativeDay
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.shortened
import cashcalibur.halleluja.design.logic.windowOf
import cashcalibur.halleluja.design.logic.worthText
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.BookingRow
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.CoinTile
import cashcalibur.halleluja.design.ui.Curve
import cashcalibur.halleluja.design.ui.Hero
import cashcalibur.halleluja.design.ui.HeroLine
import cashcalibur.halleluja.design.ui.Limited
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Nothing
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.Pick
import cashcalibur.halleluja.design.ui.Point
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Seg
import cashcalibur.halleluja.design.ui.overview.Dividends
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimEmptyState
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimPictures
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme

@Composable
fun AccountPage(id: String) {
    val books = App.books
    val a = books.account(id)
    Paged {
        when {
            a == null -> Nothing(t("This account doesn't exist."))
            a.kind == CRYPTO -> CoinPage(a)
            books.isDepot(a) && !books.isPlainDepot(a) -> DepotPage(a)
            else -> MoneyPage(a)
        }
    }
}

private fun Books.sourceOf(a: Account): String = heldBy(a) ?: balanceFrom(a, bankOf(a))

@Composable
private fun rememberBookings(id: String): List<Booking> = App.books.let { books -> remember(books, id) { books.data.bookings.filter { it.account == id } } }

@Composable
private fun CoinPage(a: Account) {
    val books = App.books
    val purse = books.purseOf(a)
    AccountHead(a) {
        Hero(t("Value today"), books.worthText(a), size = HEAD) {
            HeroLine(books.sourceOf(a))
            Doubts(listOf(a))
        }
    }
    a.address?.let { GlimText(shortened(it), Modifier.fillMaxWidth(), GlimTextStep.Subline, color = GlimTheme.colors.stoneTextMuted, textAlign = TextAlign.Center) }
    BringBack(a)
    Edit(a)
    Card(t("Crypto"), t("The app gets the prices from CoinGecko itself."), place = 2) {
        Rows {
            for (coin in purse) {
                ListRow(
                    coin.name,
                    sub = coins(coin.amount, coin.sign),
                    value = coin.price?.let { money(cents(coin.worth)) },
                    under = coin.price?.let { t("Price {price}", "price" to if (it < 10) price(it) else euros(cents(it))) },
                    tile = { CoinTile(coin.sign) },
                )
            }
        }
        if (purse.isEmpty()) GlimEmptyState(t("There's nothing here right now."), art = GlimPictures.empty, nested = true)
    }
    Latest(a)
}

@Composable
private fun DepotPage(a: Account) {
    val session = App.session
    val books = App.books
    val held = books.heldIn(a)
    val isKnown = books.positionsOf(a).isNotEmpty()
    AccountHead(a) {
        Hero(t("Value today"), money(books.worthOf(a)), size = HEAD) { HeroLine(if (isKnown) t("{sum} of it not invested", "sum" to money(a.balance)) else books.sourceOf(a)) }
    }
    BringBack(a)
    Edit(a)
    Card(t("Holdings"), place = 1) {
        Rows { for (p in held) ListRow(p.name, sub = gained(p), value = money(cents(p.pieces * p.price))) { session.open(Sheet.PositionCard(p.id)) } }
        if (held.isEmpty()) {
            val title = if (a.balance != 0L && !isKnown) t("The individual investments aren't known here.") else t("There's nothing here right now.")
            GlimEmptyState(title, art = GlimPictures.empty, nested = true)
        }
    }
    if (isKnown) Dividends(a)
    Latest(a)
}

/** An account with money on it, day by day through the month or through the next three. */
@Composable
private fun MoneyPage(a: Account) {
    val session = App.session
    val books = App.books
    var far by rememberSaveable { mutableStateOf(false) }
    val looksAhead = books.looksAhead(a)
    val isEmpty = rememberBookings(a.id).isEmpty()
    val choice = @Composable {
        if (looksAhead) Seg(t("Period"), listOf(Pick(false, t("This month")), Pick(true, t("Next 3 months"))), far) { far = it }
    }
    if (far && looksAhead) NextMonths(a, choice) else ThisMonth(a, isEmpty, choice)
    BringBack(a)
    if (a.connected || a.archived) {
        Edit(a)
    } else {
        Btn(t("Add a transaction"), GlimGlyphs.add, main = true, wide = true) { session.open(Sheet.Add(account = a.id)) }
        Btn(t("Correct the balance"), GlimGlyphs.sliders, wide = true) { session.open(Sheet.Balance(a.id)) }
        Edit(a)
    }
    if (far && looksAhead) LargePayments(a) else if (isEmpty) Nothing(t("There haven't been any transactions on this account yet.")) else Latest(a)
}

@Composable
private fun ThisMonth(a: Account, isEmpty: Boolean, choice: @Composable () -> Unit) {
    val books = App.books
    val days = remember(books, a) { books.monthOn(a) }
    val now = days.indexOfFirst { it.day == Now.today }
    var picked: Int? by remember(days.first().day) { mutableStateOf(null) }
    val at = picked ?: now
    val here = days[at]
    val label = when {
        at == now -> if (books.isDepot(a)) t("Value today") else t("Balance today")
        at < now -> t("On {day}", "day" to shortDay(here.day))
        else -> t("Expected on {day}", "day" to shortDay(here.day))
    }
    AccountHead(a) {
        Hero(label, money(here.balance), size = HEAD) {
            HeroLine(if (at == now) books.sourceOf(a) else here.list.joinToString(", ") { it.name }.ifEmpty { t("No transaction on this day") })
            if (at == now) DatedAhead(a)
        }
    }
    choice()
    if (isEmpty) return
    val points = remember(days, Now.hide) { days.map { Point(it.balance, shortDay(it.day), "${longDay(it.day)}, ${money(it.balance)}") } }
    Curve(points, at, t("Day in {month}", "month" to monthName(Now.month)), now = now, step = true) { picked = it.takeIf { i -> i != now } }
}

/** The balance of the next three months, with its lowest point named. */
@Composable
private fun NextMonths(a: Account, choice: @Composable () -> Unit) {
    val books = App.books
    val days = remember(books, a) { books.ahead(a) }
    val low = days.minBy { it.balance }
    var at by remember { mutableIntStateOf(0) }
    val here = days[at]
    AccountHead(a) {
        Hero(
            if (at == 0) t("Balance today") else t("Expected on {day}", "day" to shortDay(here.day)),
            money(here.balance),
            hint = t("The line takes in your salary, your contracts and what else you spend in a month."),
            size = HEAD,
        ) {
            HeroLine(
                if (at == 0) t("Lowest on {day}, about {sum}", "day" to shortDay(low.day), "sum" to euros(low.balance))
                else here.list.joinToString(", ") { it.name }.ifEmpty { t("No regular payment on this day") },
            )
            if (at == 0) DatedAhead(a)
        }
    }
    choice()
    val points = remember(days, Now.hide) { days.map { Point(it.balance, shortDay(it.day), t("{day}, about {sum}", "day" to longDay(it.day), "sum" to euros(it.balance))) } }
    Curve(points, at, t("Day in the next three months"), now = 0) { at = it }
    if (low.balance < 0) Note(t("You'll probably be {sum} short on {day}.", "day" to shortDay(low.day), "sum" to euros(-low.balance)), tone = GlimNoticeTone.Warn)
}

@Composable
private fun DatedAhead(a: Account) {
    if (App.books.later(a).isNotEmpty()) HeroLine(t("Transactions for later days aren't included here yet."))
}

@Composable
private fun LargePayments(a: Account) {
    val session = App.session
    val books = App.books
    val list = remember(books, a) { largeIn(books.ahead(a)) }
    Card(t("Larger payments"), place = 3) {
        Limited(list, t("Show all"), first = 6) { payment ->
            val place = books.placeOf(payment)
            ListRow(
                payment.name,
                sub = books.dayOf(payment),
                value = money(-payment.amount),
                tile = { CategoryTile(place.category, place.sub) },
                onClick = if (payment.contract == null) null else ({ session.open(books.windowOf(payment)) }),
            )
        }
        if (list.isEmpty()) GlimEmptyState(t("Nothing big is coming up in the next three months."), art = GlimPictures.empty, nested = true)
    }
}

@Composable
private fun Latest(a: Account) {
    val view = App.session.view
    val books = App.books
    val list = rememberBookings(a.id)
    if (list.isEmpty()) return
    val showAll = {
        view.listing = Listing(off = books.data.accounts.map { it.id }.toSet() - a.id, archive = a.archived)
        view.go(Page.Bookings)
    }
    Card(t("Recent"), place = 0) { Limited(list, t("Show all"), to = showAll) { BookingRow(it, relativeDay(it.day)) } }
}

/** Only whoever holds an account can change it. */
@Composable
private fun Edit(a: Account) {
    val session = App.session
    if (App.books.isMine(a)) Btn(t("Edit"), GlimGlyphs.pencil, wide = true) { session.open(Sheet.AccountCard(a.id)) }
}

@Composable
private fun BringBack(a: Account) {
    val session = App.session
    if (a.archived && App.books.isMine(a)) Btn(t("Bring back"), GlimGlyphs.restore, main = true, wide = true) { session.run { session.bringBack(a) } }
}

/** The figure in the head of an account, a little smaller than the one of a page. */
private val HEAD = 42.sp
