package cashcalibur.halleluja.design.data

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.logic.Books
import cashcalibur.halleluja.design.logic.Listing
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Range
import cashcalibur.halleluja.design.logic.Reading
import cashcalibur.halleluja.design.logic.Turn
import cashcalibur.halleluja.design.logic.monthRange

/** Which of the three heads of the overview is in view. */
enum class Head(val id: String) { Road("weg"), Glass("glas"), Circle("kreis") }

/** What the page of insights shows. */
enum class Insight { Spent, Flow, Course }

/** The pages of the app. One without a [home] is a tab, or belongs to the tab it was opened from. */
enum class Page(val home: Page? = null) {
    Overview,
    Bookings,
    Accounts,
    Contracts,
    Insights,
    Account(Accounts),
    Goals(Overview),
    Loans(Overview),
    Questions(Overview),
    Pot(Overview),
    Settings(Overview),
    Collections(Insights),
    YearReview(Insights),
    Category(Insights),
    Search,
    ;

    companion object {
        val TABS = listOf(Overview, Bookings, Accounts, Contracts, Insights)
    }
}

/** A page and what it is about, such as the id of an account. */
data class Spot(val page: Page, val id: String? = null)

/** A [spot] on the way back. Its number stays with it, so the page finds its place again. */
data class Stop(val spot: Spot, val nr: Int)

/** Which side a page comes from: tabs lie side by side, everything below them one step further in. */
enum class Way { Next, Prev, In, Out }

/** What somebody has looked for, picked and opened, which goes when they sign out. */
class View {
    var stops: List<Stop> by mutableStateOf(listOf(Stop(Spot(Page.Overview), 0)))
        private set
    var way by mutableStateOf(Way.In)
        private set
    private var count = 0

    val here: Spot get() = stops.last().spot

    /** The tab the page in view belongs to. */
    val tab: Page get() = stops.asReversed().firstNotNullOf { (spot) -> spot.page.home ?: spot.page.takeIf { it in Page.TABS } }

    /** Set while somebody goes through the questions of an empty server, which has its categories before the last of them. */
    var starting by mutableStateOf(false)
    var insight by mutableStateOf(Insight.Spent)

    /** Goes up when somebody presses the tab they are on, which leads back to its top. */
    var ups by mutableIntStateOf(0)

    var sheet: Sheet? by mutableStateOf(null)

    /** The bookings that are marked in the list, by their ids. */
    var picked: Set<String> by mutableStateOf(emptySet())
    var listing by mutableStateOf(Listing())

    /** What the assistant has read on receipts, by the ids of their bookings. */
    var readings: Map<String, Reading> by mutableStateOf(emptyMap())

    /** What is typed into the search over everything. */
    var seek by mutableStateOf("")

    /** What the evaluation adds up, or null for the running month, and the one month in it that was picked on the line. */
    var range: Range? by mutableStateOf(null)
    var focus: String? by mutableStateOf(null)

    val shownRange: Range get() = range ?: monthRange(Now.month)

    /** What was asked and answered since the start of the app. */
    var talk: List<Turn> by mutableStateOf(emptyList())

    /** Lets the pages add up the days of [r], which a month picked in a longer time may be already. */
    fun lookAt(r: Range, books: Books) {
        val shown = books.shown(shownRange, focus)
        if (r.from == shown.from && r.to == shown.to) return
        range = r
        focus = null
    }

    /** Follows a category whose page is open to its new name. */
    fun renamed(was: String, now: String) {
        stops = stops.map { if (it.spot == Spot(Page.Category, was)) it.copy(spot = Spot(Page.Category, now)) else it }
    }

    /** Opens a page. A tab always starts from the overview, so the way back is short. */
    fun go(page: Page, id: String? = null) {
        val to = Spot(page, id)
        if (to == here) return
        way = if (page !in Page.TABS) Way.In else if (here.page !in Page.TABS) Way.Out else if (page > here.page) Way.Next else Way.Prev
        val next = Stop(to, ++count)
        turn(if (page !in Page.TABS) stops + next else if (page == Page.Overview) listOf(next) else stops.take(1) + next)
    }

    /** Goes back one page. Tells whether there was one. */
    fun back(): Boolean {
        if (stops.size == 1) return false
        val before = stops[stops.size - 2].spot.page
        way = if (here.page in Page.TABS && before in Page.TABS) Way.Prev else Way.Out
        turn(stops.dropLast(1))
        return true
    }

    private fun turn(to: List<Stop>) {
        picked = emptySet()
        sheet = null
        stops = to
    }
}
