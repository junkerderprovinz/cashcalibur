package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.reply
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
}
