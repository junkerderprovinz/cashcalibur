package cashcalibur.halleluja.design.ui.bookings

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.logic.NO_CATEGORY
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Place
import cashcalibur.halleluja.design.logic.count
import cashcalibur.halleluja.design.logic.daysBetween
import cashcalibur.halleluja.design.logic.joined
import cashcalibur.halleluja.design.logic.longDay
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.outlook
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.signed
import cashcalibur.halleluja.design.logic.sortedSaid
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Cap
import cashcalibur.halleluja.design.ui.CategoryPick
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Fact
import cashcalibur.halleluja.design.ui.Facts
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.people.Sum
import cashcalibur.halleluja.design.ui.people.lasting
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/** How the money until the salary comes about. */
@Composable
fun FreeWindow() {
    val books = App.books
    val free = books.free
    val names = books.active.filter { it.name != free.from }.map { named(it.name) }
    val others = if (names.size > 3) t("Your other accounts") else joined(names)
    val end = "day" to shortDay(books.payday.day)
    val facts = buildList {
        add(Fact(free.from?.let { t("Balance of {account}", "account" to named(it)) } ?: t("Account balance"), money(free.balance)))
        for (b in free.debits) add(Fact("${b.name}, ${books.dayOf(b)}", signed(b.amount)))
        for (c in free.reserves) add(Fact(t("Set aside for {name}", "name" to c.name), signed(-(c.saved ?: 0))))
        if (free.left < 0) {
            add(Fact(t("Short by"), money(-free.left), strong = true))
        } else {
            add(Fact(t("Left to spend"), money(free.left), strong = true))
            add(Fact(plural(free.days, "Spread over 1 day", "Spread over {n} days"), t("{amount} a day", "amount" to money(free.perDay))))
        }
    }
    SheetFrame(t("How this amount adds up")) {
        Said(
            if (books.paid) t("The contracts due before your salary on {day} come off your balance. What's left after that is yours to spend.", end)
            else t("The contracts still due by the end of the month on {day} come off your balance. What's left after that is yours to spend.", end),
        )
        Facts(facts)
        val ahead = t("If you keep spending as you have so far in {month}, {outlook}.", "month" to monthName(Now.month), "outlook" to books.outlook)
        val aside = when (names.size) {
            0 -> ""
            1 -> t("{accounts} doesn't count here.", "accounts" to others)
            else -> t("{accounts} don't count here.", "accounts" to others)
        }
        Note("$ahead $aside".trim())
    }
}

/** What a day ahead brings: the salary, or a payment that is not a contract. */
@Composable
fun ComingWindow(id: String) {
    val books = App.books
    val b = lasting(books.data.upcoming.find { it.id == id }) ?: return
    val past = remember(books, b) { books.data.bookings.filter { it.name == b.name && it.account == b.account }.take(3) }
    val day = "day" to longDay(b.day)
    val n = daysBetween(Now.today, b.day)
    SheetFrame(b.name) {
        Sum(signed(b.amount), if (n <= 0) t("{day}, today", day) else if (n == 1) t("{day}, tomorrow", day) else t("{day}, in {n} days", day, "n" to n))
        Facts(listOf(Fact(t("Account"), accountName(b.account)), Fact(t("Category"), named(b.sub ?: b.category ?: NO_CATEGORY))))
        if (past.isNotEmpty()) {
            Cap(t("Most recently"))
            Facts(past.map { Fact(shortDay(it.day), signed(it.amount)) })
        }
    }
}

@Composable
fun BulkWindow() {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    val ids = session.view.picked.filter { books.booking(it) != null }
    fun put(place: Place) = session.run {
        if (busy.on) return@run
        val sorted = busy.run { session.attempt { session.act(command("sortMany", "ids" to ids, "place" to WIRE.encodeToJsonElement(place))).jsonPrimitive.int } } ?: return@run
        session.view.picked = emptySet()
        session.close()
        session.sayDone(sortedSaid(sorted, ids.size, place))
    }
    SheetFrame(plural(ids.size, "Categorise 1 transaction", "Categorise {n} transactions"), steady = true, foot = { Btn(t("Cancel"), GlimGlyphs.close) { session.close() } }) {
        CategoryPick(null, income = true) { put(it) }
    }
}

/** Everything the assistant would sort. Nothing moves before the yes. */
@Composable
fun SuggestionsWindow() {
    val session = App.session
    val all = App.books.suggested
    val busy = rememberBusy()
    var off by remember { mutableStateOf(emptySet<Pair<String, Place>>()) }
    val ids = all.filter { it.name to it.place !in off }.flatMap { it.ids }
    fun take() = session.run {
        val sorted = busy.run { session.attempt { session.act(command("takeIdeas", "ids" to ids)).jsonPrimitive.int } } ?: return@run
        session.close()
        session.sayDone(plural(sorted, "1 transaction now has a category.", "{n} transactions now have a category."))
    }
    SheetFrame(
        t("Suggestions from your AI"),
        steady = true,
        foot = {
            Btn(t("Not now"), GlimGlyphs.close) { session.close() }
            Btn(plural(ids.size, "Use {n}", "Use {n}"), GlimGlyphs.check, main = true, enabled = ids.isNotEmpty() && !busy.on, busy = busy.on) { take() }
        },
    ) {
        Said(t("Switch off what doesn't fit. Later transactions of the same name are then categorised without being asked."))
        Rows {
            for (s in all) {
                val key = s.name to s.place
                SwitchRow(s.name, key !in off, "${named((s.place.sub ?: s.place.category).orEmpty())}, ${count(s.ids.size)}", tile = { CategoryTile(s.place.category, s.place.sub) }) { off = if (it) off - key else off + key }
            }
        }
    }
}
