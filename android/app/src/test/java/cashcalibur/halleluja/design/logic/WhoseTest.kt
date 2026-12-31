package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Landed
import cashcalibur.halleluja.design.data.Period
import cashcalibur.halleluja.design.data.Person
import cashcalibur.halleluja.design.data.Prefs
import cashcalibur.halleluja.design.data.WidgetPrefs
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.reply
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

private fun own(id: String, name: String, kind: String = "bar") = Account(id = id, holder = "1", name = name, kind = kind)
private fun ofBank(id: String, name: String, kind: String = "giro") = Account(id = id, holder = "1", name = name, bank = "Hafenbank", connected = true, kind = kind)

class WhoseTest {
    private val giro = ofBank("6", "Girokonto")
    private val usual = listOf(own("1", "Haushalt"), own("2", "Tagesgeld", "sparen"), own("3", "Bargeld"), own("4", "Altes Depot", "depot").copy(bank = "Nordbank"), own("5", "Früher").copy(archived = true), giro)
    private fun books(accounts: List<Account>, people: List<Person> = emptyList()) = Books(reply().copy(accounts = accounts, people = people))
    private fun books(vararg accounts: Account) = books(accounts.toList())
    private val List<Account>.names get() = map { it.name }

    @Test
    fun `a bank account can be what is kept by hand, but no cash and nothing archived`() {
        assertEquals(listOf("Haushalt", "Tagesgeld", "Altes Depot"), books(usual).byHand.names)
        assertEquals(listOf("Haushalt", "Tagesgeld"), books(usual).candidates(ofBank("7", "Giro")).names)
    }

    @Test
    fun `a depot and coins are only offered what they could be`() {
        assertEquals(listOf("Haushalt", "Altes Depot"), books(usual).candidates(ofBank("7", "Depot", "depot")).names)
        assertEquals(listOf("Haushalt"), books(usual).candidates(ofBank("7", "Wallet", CRYPTO)).names)
    }

    @Test
    fun `an account that was picked for one of the bank is not offered for a later one`() {
        val asked = listOf(ofBank("7", "Giro"), ofBank("8", "Zweites Giro"), ofBank("9", "Sparbuch"))
        val picks = mapOf("7" to null, "8" to "1")
        assertEquals(listOf(listOf("Haushalt", "Tagesgeld"), listOf("Haushalt", "Tagesgeld"), listOf("Tagesgeld")), asked.map { books(usual).left(it, asked, picks).names })
    }

    @Test
    fun `asks only about what has just come`() {
        val before = books(usual).newest
        assertEquals(emptyList<Account>(), books(usual).brought(before))
        assertEquals(listOf("Neu"), books(usual + ofBank("7", "Neu") + own("8", "Kasse")).brought(before).names)
    }

    @Test
    fun `accounts are counted, not sorted by their digits`() = assertEquals(10L, books(own("9", "Alt"), own("10", "Neu")).newest)

    @Test
    fun `has nothing to ask where no account is kept by hand`() = assertEquals(emptyList<Account>(), books(own("1", "Bargeld"), ofBank("2", "Giro")).brought(0))

    @Test
    fun `a depot can only be another depot`() {
        val books = books(own("1", "Gold", "giro").copy(sort = "kreditkarte"), own("2", "Zinsen", "sparen").copy(sort = "festgeld"), own("3", "Aktien", "depot"))
        assertEquals(listOf("Gold", "Zinsen"), books.candidates(ofBank("7", "Visa")).names)
        assertEquals(listOf("Aktien"), books.candidates(ofBank("7", "Depot", "depot")).names)
    }

    @Test
    fun `the widget follows an account that goes on as another one`() {
        val join = command("joinAccount", "id" to "6", "with" to "1")
        assertEquals(listOf(join), joining(giro, usual[0], Prefs()))
        val widget = mapOf("shows" to "1", "hide" to true, "period" to mapOf("kind" to "month", "from" to "", "to" to ""))
        assertEquals(listOf(join, command("prefs", "patch" to mapOf("widget" to widget))), joining(giro, usual[0], Prefs(widget = WidgetPrefs("6", hide = true, Period()))))
    }

    @Test
    fun `an account somebody shares with me is never one of my bank`() {
        val books = books(own("1", "Haushaltskonto").copy(holder = "2"), own("2", "Sparbuch"), ofBank("3", "Giro"), ofBank("4", "Giro").copy(holder = "2"))
        assertEquals(listOf("Sparbuch"), books.candidates(books.data.accounts[2]).names)
        assertEquals(listOf("3"), books.brought(2).map { it.id })
    }

    @Test
    fun `what has just come can be shared, whichever way it came`() =
        assertEquals(listOf("Neu", "Kasse"), books(usual + ofBank("7", "Neu") + own("8", "Kasse") + ofBank("9", "Giro").copy(holder = "2")).fresh(6).names)

    @Test
    fun `a name means my own account, even where somebody shares one that is called the same`() {
        val books = books(own("1", "Girokonto").copy(holder = "2"), own("2", "Girokonto"), own("3", "Haushalt").copy(holder = "2"))
        assertEquals("2", books.accountNamed("Girokonto")?.id)
        assertNull(books.accountNamed("Haushalt"))
    }

    @Test
    fun `a bank that was just allowed is asked about with what it brings, also before that is here`() {
        val before = listOf(own("1", "Haushalt"), ofBank("2", "Giro").copy(bank = "Nordbank"))
        assertEquals(Landed("Hafenbank", 2), books(before).landed("Hafenbank", 2))
        assertEquals(Landed("Hafenbank", 2), books(before + ofBank("3", "Giro")).landed("Hafenbank", 2))
        assertNull(books(before + ofBank("3", "Giro").copy(bank = "Nordbank")).landed("Hafenbank", 2))
        assertNull(books(before).landed("Hafenbank", null))
    }

    @Test
    fun `a bank is only asked about where there is something to pick or somebody to share with`() {
        assertNull(books(ofBank("2", "Giro")).landed("Hafenbank", 1))
        assertEquals(Landed("Hafenbank", 1), books(listOf(ofBank("2", "Giro")), listOf(Person("1", "Jane"), Person("2", "Mara"))).landed("Hafenbank", 1))
    }
}
