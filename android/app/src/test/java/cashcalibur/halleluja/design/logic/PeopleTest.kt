package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Person
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Test

class PeopleTest {
    private val mine = account("1").copy(shared = listOf("2"))
    private val other = account("2")
    private val books = Books(reply().copy(accounts = listOf(mine, other)))

    @Test
    fun `an account is offered where somebody does not see it yet`() =
        assertEquals(listOf(command("share", "account" to "2", "with" to listOf("2"))), books.turnFor(listOf("1", "2"), "2"))

    @Test
    fun `accounts are taken back once every one is offered`() =
        assertEquals(listOf(command("share", "account" to "1", "with" to emptyList<String>())), books.turnFor(listOf("1"), "2"))

    private fun standing(p: Person, vararg accounts: Account) = Books(reply().copy(people = listOf(p), accounts = accounts.toList())).standingOf(p)

    @Test
    fun `the list of people says what each of them sees`() {
        speak(Language.English)
        val mara = Person("2", "Mara")
        assertEquals("Sees Current account", standing(mara, mine, other))
        assertEquals("Sees Current account and 1 more", standing(mara, mine, other.copy(shared = listOf("2"))))
        assertEquals("Hasn't answered yet", standing(mara, other.copy(asked = listOf("2"))))
        assertEquals("Sees nothing of yours", standing(mara, other))
        assertEquals("Invited, but not here yet", standing(mara.copy(joined = false), other))
    }

    @Test
    fun `somebody without a name is asked for one`() {
        speak(Language.English)
        assertEquals("That's you", standing(Person("1", "Alex")))
        assertEquals("Name and picture", standing(Person("1", "")))
    }
}
