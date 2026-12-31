package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.EARNED
import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Feed
import cashcalibur.halleluja.design.data.Goal
import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.data.Joint
import cashcalibur.halleluja.design.data.Ki
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.data.Saver
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class GoalsTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private fun savings(id: String, name: String = "Konto $id", holder: String = "1") = account(id, name, 100_000).copy(kind = "sparen", holder = holder)
    private fun rate(day: String, name: String = "Sparrate", amount: Long = -10_000) = booking(day.filter(Char::isDigit), name, day, amount)
    private fun house(monthly: Long) = Goal("1", "Haus", "haus", 10_000_000, monthly = monthly, account = "1")

    private val holiday = Goal("1", "Urlaub", "strand", 100_000, 10_000, 10_000, "1", listOf(Feed("Sparrate|1", 10_000)))
    private fun fedOn(day: String, accounts: List<Account> = listOf(savings("1", "Tagesgeld"))) = reply().copy(accounts = accounts, goals = listOf(holiday), bookings = listOf(rate(day))).books()

    private fun common(vararg parts: Long, owner: String = "1", end: String? = "2027-05") =
        Goal("4", "Sofa", "sofa", 100_000, parts[0], account = "1", joint = Joint(owner, parts.mapIndexed { i, saved -> Saver("${i + 1}", saved) }, end))

    private fun shown(vararg goals: Goal, bookings: List<Booking> = emptyList()) =
        reply().copy(accounts = listOf(savings("1"), savings("2", holder = "2").copy(meant = 30_000)), goals = goals.toList(), bookings = bookings).books()

    @Test
    fun `a goal names the month it is reached in`() {
        assertEquals("2035-04", goalEnd(house(100_000)))
        assertEquals("fertig im April 2035", reply().books().goalLine(house(100_000)))
    }

    @Test
    fun `a goal says so when it lies more than a hundred years away`() {
        assertNull(goalEnd(house(100)))
        assertEquals(listOf("fertig in über 100 Jahren", "ohne festen Betrag im Monat"), listOf(100L, 0).map { reply().books().goalLine(house(it)) })
    }

    @Test
    fun `a goal is new to have been reached once, and never if it was before`() {
        var reached = false
        val isNew = onceReached { reached }
        assertFalse(isNew())
        reached = true
        assertEquals(listOf(true, false), listOf(isNew(), isNew()))
        assertFalse(onceReached { reached }())
    }

    @Test
    fun `a goal promises only what still arrives`() {
        assertEquals(listOf<Any>(10_000L, "fertig im September 2027"), fedOn("2026-12-01").run { listOf(arriving(holiday), goalLine(holiday)) })
        assertEquals(listOf<Any>(0L, "zurzeit kommt nichts dazu"), fedOn("2026-10-01").run { listOf(arriving(holiday), goalLine(holiday)) })
    }

    @Test
    fun `a goal keeps its feeds on its account and where their money ends up`() {
        val transfer = holiday.withFeeds(listOf(Feed("Sparrate|1>2", 100)))
        assertEquals(100L, transfer.monthly)
        assertEquals(listOf(true, true, false), listOf("1", "2", "3").map { keepsFeeds(transfer, it) })
        assertFalse(keepsFeeds(holiday.withFeeds(emptyList()), "1"))
    }

    @Test
    fun `a goal on an archived account can still be moved`() {
        val books = fedOn("2026-12-01", listOf(savings("1", "Tagesgeld").copy(archived = true), savings("2", "Neu"), savings("3", "Depot").copy(kind = "depot")))
        assertEquals(listOf(listOf("Tagesgeld", "Neu"), listOf("Neu")), listOf("1", null).map { now -> books.holders(now).map { it.name } })
    }

    @Test
    fun `money that goes aside in the same amount for three months is a standing order`() {
        val rates = listOf("2026-11-02", "2026-10-02", "2026-09-02").map { rate(it) } + rate("2026-11-03", "Einmal")
        val books = reply().copy(
            accounts = listOf(savings("1")), categories = listOf(Category(name = "Sparen", kind = Kind.Save)), bookings = rates.map { it.copy(category = "Sparen") },
            goals = listOf(holiday.copy(feeds = listOf(Feed("Sparrate|1", 4000)))),
        ).books()
        val found = books.standing.single()
        assertEquals(Standing("Sparrate|1", "Sparrate", null, 10_000, "1", rates[0].copy(category = "Sparen")), found)
        assertEquals(found, books.standingOf(books.data.bookings.last()))
        assertEquals(listOf(6000L, 10_000L), listOf(books.spareOf(found), books.spareOf(found, but = "1")))
        assertEquals(listOf("Urlaub"), books.fedBy(found.key).map { it.name })
    }

    @Test
    fun `money that goes to a hidden account every month feeds no goal`() {
        fun every(name: String, to: String?) = listOf("2026-11", "2026-10", "2026-09").map { rate("$it-03", name).copy(id = "$it$name", route = listOf("1", to)) }
        val books = shown(bookings = every("Sparen", "2") + every("Haushalt", null))
        assertEquals(listOf("Sparen" to "2"), books.standing.map { it.name to it.lands })
        assertEquals("Haushalt|1>", books.data.bookings.first { it.name == "Haushalt" }.feedKey)
    }

    @Test
    fun `a common goal is as far as everybody together has brought it`() {
        val books = reply().books()
        val open = common(20_000, 35_050)
        assertEquals(listOf<Any>(55_050L, false, "Zu zweit, fertig im Mai 2027"), listOf(open.inside, open.done, books.goalLine(open)))
        val reached = common(20_000, 70_000, 10_000)
        assertEquals(listOf<Any>(true, "Zu dritt, geschafft"), listOf(reached.done, books.goalLine(reached)))
        assertEquals("Zu 8, noch offen", books.goalLine(common(*LongArray(8), owner = "2", end = null)))
    }

    @Test
    fun `only the own part counts for the free money and the sum of all goals`() {
        val open = common(20_000, 35_000)
        assertEquals(75_000L, shown(open, common(5000).copy(id = "5", joint = null)).unplanned("1"))
        assertEquals(listOf(65_000L, 20_000L), listOf(open.ownTarget, common(20_000, 90_000).ownTarget))
    }

    @Test
    fun `what others have put aside on a shared account is not free either`() = assertEquals(70_000L, shown().unplanned("2"))

    @Test
    fun `whoever shares a goal decides on it`() {
        val books = reply().books()
        assertEquals(listOf(true, false), listOf("1", "2").map { books.isOwner(common(0, 0, owner = it)) })
        assertTrue(books.isOwner(holiday))
        assertEquals(listOf("2"), books.savers(common(0, 0)))
    }

    @Test
    fun `a booking adds to a common goal only for whoever pays it`() {
        fun rates(name: String, from: String, to: String) = listOf("2026-09", "2026-10", "2026-11").map { rate("$it-03", name, -5000).copy(id = "$it$name", account = from, route = listOf(from, to)) }
        val books = shown(bookings = rates("Rate", "2", "1") + rates("Eigene", "1", "2"))
        fun fits(g: Goal) = books.standing.filter { books.canFeed(it, g) }.map { it.name }
        assertEquals(emptyList<String>(), fits(common(20_000, 0)))
        assertEquals(listOf("Rate"), fits(common(20_000).copy(joint = null)))
        val loose = common(0, 0).copy(account = null)
        assertTrue(loose.isLoose)
        assertEquals(listOf("Eigene"), fits(loose))
    }

    private val far = holiday.copy(id = "2", name = "Haus", target = 1_000_000, feeds = emptyList(), monthly = 5000)

    /** What the assistant suggests when each finished month leaves this much. */
    private fun idea(left: Long, goals: List<Goal> = listOf(far, holiday.copy(feeds = emptyList())), ki: Ki = Ki(on = true), seen: List<String> = emptyList()): SavingIdea? {
        val salaries = listOf("2026-11-28", "2026-10-28", "2026-09-28", "2026-08-01").map { booking(it.filter(Char::isDigit), "Gehalt", it, left, INCOME) }
        return reply().copy(accounts = listOf(savings("1")), categories = listOf(EARNED), goals = goals, bookings = salaries, ki = ki).books().savingIdea(seen)
    }

    @Test
    fun `half of what is left over goes to the closest goal, in tens and up to eighty`() {
        val found = idea(5999)!!
        assertEquals(listOf<Any>("Urlaub", 2000L, 5999L, "2027-08"), listOf(found.goal.name, found.more, found.over, found.end))
        assertEquals(listOf(1000L, 8000L, 8000L), listOf(2000L, 16_000L, 90_000L).map { idea(it, listOf(far))!!.more })
    }

    @Test
    fun `nothing is suggested where it would not help or nobody wants it`() {
        assertNull(idea(1999))
        assertNull(idea(-5000))
        assertNull(idea(50_000, seen = listOf(SAVING_IDEA)))
        assertNull(idea(50_000, ki = Ki(on = true, saving = false)))
        assertNull(idea(50_000, ki = Ki()))
        assertNull(idea(50_000, goals = listOf(holiday.copy(feeds = emptyList(), monthly = 0), common(20_000, 0))))
        assertNull("the end stays the same", idea(50_000, goals = listOf(far.copy(target = 11_000, saved = 10_000))))
    }

    @Test
    fun `a goal goes to the server with everything it needs`() {
        val said = """{"do":"putGoal","goal":{"id":null,"name":"Urlaub","art":"strand","target":100000,"saved":0,"monthly":0,"account":"1","feeds":[],"shared":["2"]}}"""
        assertEquals(Json.parseToJsonElement(said), putGoal(Goal("", "Urlaub", "strand", 100_000, account = "1"), listOf("2")))
    }

    @Test
    fun `money that goes into a goal without an account takes one along`() {
        assertEquals(Json.parseToJsonElement("""{"do":"payIn","id":"1","amount":-500}"""), payIn(holiday, "1", -500))
        val both = payIn(holiday.copy(account = null), "3", 500)
        assertEquals("all", both["do"]?.jsonPrimitive?.content)
        assertEquals(listOf("putGoal", "payIn"), both.getValue("commands").jsonArray.map { it.jsonObject["do"]?.jsonPrimitive?.content })
        assertEquals("3", both.getValue("commands").jsonArray[0].jsonObject["goal"]?.jsonObject?.get("account")?.jsonPrimitive?.content)
    }

    @Test
    fun `only free money goes into a goal, and only what is in it comes out`() {
        val books = shown(common(20_000).copy(joint = null))
        val goal = books.data.goals.single()
        assertEquals(listOf(80_000L, 20_000L, null), listOf(books.mostFor(goal, "1", true), books.mostFor(goal, "1", false), books.mostFor(goal, null, true)))
        assertEquals(0L, shown(common(120_000).copy(joint = null)).mostFor(goal, "1", true))
    }

    @Test
    fun `others can join a goal on an account of one's own and a common one of one's own`() {
        val own = common(0).copy(joint = null)
        val goals = listOf(own, own.copy(account = "2"), own.copy(account = null), common(0, 0), common(0, 0, owner = "2"))
        assertEquals(listOf(true, false, false, true, false), goals.map(shown()::canShare))
    }

    @Test
    fun `a new goal starts on an account to save on`() {
        fun usual(vararg accounts: Account) = reply().copy(accounts = accounts.toList()).books().usualHolder()
        assertEquals("2", usual(account("1"), savings("2")))
        assertEquals("1", usual(account("1"), savings("2").copy(sort = "festgeld")))
        assertNull(usual())
    }
}
