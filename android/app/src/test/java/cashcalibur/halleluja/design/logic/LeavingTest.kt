package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.data.Bank
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Goal
import cashcalibur.halleluja.design.data.Loan
import cashcalibur.halleluja.design.data.Person
import cashcalibur.halleluja.design.data.Prefs
import cashcalibur.halleluja.design.data.Reply
import cashcalibur.halleluja.design.data.WidgetPrefs
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test

class LeavingTest {
    private val savings = account("1", "Tagesgeld")
    private val usual = reply().copy(
        accounts = listOf(savings),
        people = listOf(Person("1", "Lina"), Person("2", "Mara"), Person("3", "Kim")),
        contracts = listOf("Handy", "Strom", "Kredit", "Musik").map { Contract(name = it, amount = -100) } + Contract(name = "Zeitung", amount = -100, until = "2026-04"),
    )
    private fun Reply.debited(vararg of: Pair<String, String>) = copy(bookings = of.mapIndexed { i, (account, contract) -> booking("$i", contract).copy(account = account, contract = contract) })
    private fun goal(id: String, account: String) = Goal(id, "Urlaub", target = 100, account = account)

    @Before
    fun start() {
        settle()
        speak(Language.German)
    }

    @Test
    fun `deleting an account names the goals that go and the contracts that stay`() {
        val empty = Books(usual.copy(goals = listOf(goal("1", "1"), goal("2", "1"), goal("3", "2"))))
        assertEquals("Auf diesem Konto gibt es keine Buchungen. 2 Sparziele darauf verschwinden auch.", empty.whatGoes(savings))
        assertEquals("Alle Sparziele bleiben erhalten", empty.whatStays(savings))

        val synced = savings.copy(bank = "Hafenbank", connected = true)
        val books = Books(usual.debited("1" to "Handy", "1" to "Strom", "1" to "Zeitung", "2" to "Strom").copy(goals = listOf(goal("1", "1")), accounts = listOf(synced), banks = listOf(Bank("Hafenbank"))))
        assertEquals(
            "Die 3 Buchungen dieses Kontos verschwinden mit, auch aus der Auswertung. Ein Sparziel darauf verschwindet auch. Die Verbindung zu Hafenbank wird getrennt. Ein Vertrag wurde nur hier abgebucht. Er bleibt und zählt weiter mit.",
            books.whatGoes(synced),
        )
        assertEquals("Alle Buchungen und Sparziele bleiben erhalten", books.whatStays(synced))
    }

    @Test
    fun `only the contracts of loans stay when the others go along`() {
        val owing = usual.copy(loans = listOf(Loan("1", "Kredit", sum = 100, rate = 1.0, pay = 10, from = "2026-01")))
        fun said(reply: Reply, along: Boolean) = Books(reply).whatGoes(savings, along).substringAfter("Auswertung. ")
        val two = owing.debited("1" to "Handy", "1" to "Kredit")
        assertEquals(OnlyHere(1, 1), Books(two).onlyHere(savings))
        assertEquals("2 Verträge wurden nur hier abgebucht. Sie bleiben und zählen weiter mit.", said(two, false))
        assertEquals("Ein Vertrag wurde nur hier abgebucht. Er verschwindet auch. Der Vertrag eines Kredits bleibt und zählt weiter mit.", said(two, true))
        assertEquals("2 Verträge wurden nur hier abgebucht. Sie verschwinden auch. Der Vertrag eines Kredits bleibt und zählt weiter mit.", said(owing.debited("1" to "Handy", "1" to "Kredit", "1" to "Musik"), true))
        assertEquals("Ein Vertrag wurde nur hier abgebucht. Er bleibt und zählt weiter mit.", said(owing.debited("1" to "Kredit"), false))
    }

    @Test
    fun `an account with nothing on it takes nothing along`() {
        assertEquals("Auf diesem Konto gibt es keine Buchungen.", Books(usual).whatGoes(savings))
        assertNull(Books(usual).whatStays(savings))
    }

    @Test
    fun `whoever sees an account does so no more once it is deleted`() {
        fun said(vararg people: String) = Books(usual).whatGoes(savings.copy(shared = people.toList())).substringAfter("Buchungen. ")
        assertEquals("Auch Mara sieht es dann nicht mehr.", said("2"))
        assertEquals("Auch Mara und Kim sehen es dann nicht mehr.", said("2", "3"))
    }

    @Test
    fun `the last account of a bank takes the connection and the widget along`() {
        val a = savings.copy(bank = "Hafenbank", connected = true)
        val archive = command("patchAccount", "id" to "1", "archived" to true)
        val books = Books(usual.copy(accounts = listOf(a), prefs = Prefs(widget = WidgetPrefs("1"))))
        assertEquals(listOf(command("dropBank", "name" to "Hafenbank"), archive, WidgetPrefs().showing("free")), books.leaving(a, archive))
        val two = Books(usual.copy(accounts = listOf(a, a.copy(id = "2"))))
        assertEquals(listOf(archive), two.leaving(a, archive))
        assertNull(books.cutBy(a.copy(archived = true)))
    }

    @Test
    fun `what was deleted is told with everything that went along`() {
        assertEquals("Tagesgeld ist gelöscht.", deleted(savings, 0, 0, null))
        assertEquals("Tagesgeld ist gelöscht, mit 3 Buchungen und 2 Verträgen. Hafenbank ist getrennt.", deleted(savings, 3, 2, "Hafenbank"))
    }
}
