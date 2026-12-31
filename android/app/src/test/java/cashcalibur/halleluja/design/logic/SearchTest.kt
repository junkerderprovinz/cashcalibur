package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Goal
import cashcalibur.halleluja.design.data.Loan
import cashcalibur.halleluja.design.data.Me
import cashcalibur.halleluja.design.data.Project
import cashcalibur.halleluja.design.data.Reply
import cashcalibur.halleluja.design.data.Sub
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import kotlinx.serialization.json.JsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class SearchTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private fun contract(name: String, amount: Long, category: String = "Wohnen") = Contract(name, name, amount, category = category)
    private fun Reply.finds(typed: String) = books().found(typed)
    private val owner get() = reply(person = Me("1", owner = true))

    @Test
    fun `finds a word in every kind of thing`() {
        val all = reply().copy(
            accounts = listOf(account("1", "Autokonto")),
            contracts = listOf(contract("Autoversicherung", 41_260)),
            bookings = listOf(booking("1", "Autohaus Berg")),
            goals = listOf(Goal("1", "Neues Auto", target = 100_000)),
            projects = listOf(Project("1", "Autoreise", from = "2026-01-01", to = "2026-02-01")),
            categories = listOf(Category(name = "Mobilität", subs = listOf(Sub("Autoteile")))),
        ).finds(" AUTO ")
        assertEquals(listOf("Autokonto", "Autoversicherung", "Neues Auto", "Autoreise", "Autohaus Berg"), listOf(all.accounts.single().name, all.contracts.single().name, all.goals.single().name, all.projects.single().name, all.bookings.single().name))
        assertEquals(listOf("Mobilität" to "Autoteile"), all.categories.map { it.category.name to it.sub })
    }

    @Test
    fun `finds nothing before a word is typed`() {
        assertTrue(reply().copy(bookings = listOf(booking("1", "Bäcker"))).finds("  ").isEmpty)
    }

    @Test
    fun `finds amounts of bookings and contracts`() {
        val data = reply().copy(accounts = listOf(account()), contracts = listOf(contract("Handy", 1499), contract("Miete", 89_000)), bookings = listOf(booking("2", "Bäcker", amount = -1499), booking("1", "Kino")))
        assertEquals(listOf("Handy"), data.finds("14,99").contracts.map { it.name })
        assertEquals(listOf("Bäcker"), data.finds("14,99 €").bookings.map { it.name })
    }

    @Test
    fun `a loan stands for its contract`() {
        val found = reply().copy(contracts = listOf(contract("Autokredit", 16_943)), loans = listOf(Loan("1", "Autokredit", sum = 1_000_000, rate = 3.0, pay = 16_943, from = "2026-01"))).finds("auto")
        assertEquals(emptyList<Contract>() to listOf("Autokredit"), found.contracts to found.loans.map { it.name })
    }

    @Test
    fun `names that begin with the word come first`() {
        val found = reply().copy(contracts = listOf(contract("Mein Strom", 100), contract("Handy", 100, "Strom"), contract("Stromwerk", 100))).finds("strom")
        assertEquals(listOf("Stromwerk", "Mein Strom", "Handy"), found.contracts.map { it.name })
    }

    @Test
    fun `archived accounts come last`() {
        val found = reply().copy(accounts = listOf(account("1", "Giro alt").copy(archived = true), account("2", "Mein Giro"))).finds("giro")
        assertEquals(listOf("Mein Giro", "Giro alt"), found.accounts.map { it.name })
    }

    @Test
    fun `knows settings by other words and leaves out what somebody cannot use`() {
        fun Reply.settings(word: String) = finds(word).settings.map { it.name }
        assertTrue("Passwort" in owner.settings("kennwort"))
        assertTrue("Automatische Sicherung" in owner.copy(backups = JsonObject(emptyMap())).settings("backup"))
        assertFalse("Automatische Sicherung" in reply(person = Me("1", "Mara", owner = false)).settings("backup"))
    }

    @Test
    fun `finds what is still under guarantee by that word`() {
        val data = reply().copy(bookings = listOf(booking("3", "Waschmaschine").copy(guarantee = "2099-01-01"), booking("2", "Toaster").copy(guarantee = "2020-01-01"), booking("1", "Kino")))
        assertEquals(listOf(listOf("Waschmaschine"), emptyList()), listOf("garantie", "kino").map { word -> data.finds(word).receipts.map { it.name } })
    }

    @Test
    fun `keeps the last five words, the newest first and each only once`() {
        assertEquals(listOf("strom", "Peru"), withLatest(listOf("Strom", "Peru"), " strom "))
        assertEquals(listOf("f", "a", "b", "c", "d"), withLatest(listOf("a", "b", "c", "d", "e"), "f"))
        assertEquals(listOf("a"), withLatest(listOf("a"), "  "))
    }
}
