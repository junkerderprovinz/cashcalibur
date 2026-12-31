package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Person
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

class ArrivalTest {
    private val people = listOf(Person("1", "Alex", owner = true), Person("2", "Mara"))
    private fun books(vararg accounts: Account) = Books(reply().copy(accounts = accounts.toList(), people = people))
    private val books = books(account("1", "Giro"), account("2", "Haushalt").copy(holder = "2"))
    private fun hints(vararg accounts: Arriving, undated: Int = 0, trades: Int = 0) = books.hints(Haul(accounts = accounts.toList(), undated = undated, trades = trades)).plain()

    @Before
    fun start() = speak(Language.German)

    @Test
    fun `says where the bookings of a file without an account name go`() {
        assertEquals("In der Datei steht kein Kontoname. Die Buchungen kommen zu „Giro“.", hints(Arriving("", "1", 1)))
        assertEquals("In der Datei steht kein Kontoname. Für die Buchungen entsteht ein neues Konto.", hints(Arriving("", null, 1)))
        assertEquals("", hints(Arriving("Sparbuch", null, 1)))
    }

    @Test
    fun `counts what stays behind`() {
        assertEquals("Eine Zeile bleibt weg, weil ich ihr Datum nicht lesen kann.", hints(undated = 1))
        assertEquals("3 Zeilen bleiben weg, weil ich ihr Datum nicht lesen kann.", hints(undated = 3))
        assertEquals("Eine Depotbuchung bleibt weg, weil ich nur Geldkonten übernehme.", hints(trades = 1))
        assertEquals("1.200 Depotbuchungen bleiben weg, weil ich nur Geldkonten übernehme.", hints(trades = 1200))
    }

    @Test
    fun `names new accounts where no booking came with them`() {
        val (here, new) = Arriving("Giro", "1", 1) to Arriving("Sparbuch", null, 1)
        assertEquals("2 Buchungen aus YNAB sind jetzt hier.", arrived(2, listOf(here, new), "YNAB"))
        assertEquals("1 Buchung aus YNAB ist jetzt hier.", arrived(1, listOf(here), "YNAB"))
        assertEquals("1 Konto aus YNAB ist jetzt hier.", arrived(0, listOf(here, new), "YNAB"))
        assertEquals("Es war schon alles da.", arrived(0, listOf(here), "YNAB"))
    }

    @Test
    fun `names the account every part of a file goes to`() = assertEquals(listOf("zu Giro", "zu Haushalt, von Mara", "neu"), listOf("1", "2", null).map(books::goal))

    @Test
    fun `offers every account but coins and what is put away, my own first`() {
        val books = books(account("1").copy(holder = "2"), account("2"), account("3").copy(kind = CRYPTO), account("4").copy(archived = true), account("5").copy(kind = "depot"))
        assertEquals(listOf("2", "5", "1"), books.takers.map { it.id })
    }

    @Test
    fun `a statement only goes to an account of somebody else that was picked`() {
        assertEquals("account" to "1", books.destination("Giro", null))
        assertEquals("name" to "Haushalt", books.destination("Haushalt", null))
        assertEquals("account" to "2", books.destination("Haushalt", "2"))
    }

    @Test
    fun `nothing is chosen for a file that was just picked`() = assertEquals("""{"accounts":[]}""", choices(null, null, null).toString())

    @Test
    fun `choices name the columns, the account and a place for every category`() {
        val sorted = listOf(Sorting("Leben", "Essen", 3, Target("Lebensmittel", "Supermarkt")), Sorting("", "Rest", 1))
        assertEquals(
            """{"columns":{"day":0,"amount":2},"accounts":[{"name":"","to":null}],"places":[{"group":"Leben","name":"Essen","place":{"category":"Lebensmittel","sub":"Supermarkt"}},{"group":"","name":"Rest","place":null}]}""",
            choices(mapOf(Role.Day to 0, Role.Amount to 2), "", sorted).toString(),
        )
        assertEquals("""{"accounts":[{"name":"","to":"7"}]}""", choices(null, "7", null).toString())
    }
}
