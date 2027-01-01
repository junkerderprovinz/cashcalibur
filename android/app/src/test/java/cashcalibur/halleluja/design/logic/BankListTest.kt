package cashcalibur.halleluja.design.logic

import org.junit.Assert.assertEquals
import org.junit.Test

class BankListTest {
    private fun bank(name: String, country: String) = Listed(name, country, personal = true)
    private val list = listOf(bank("Banque du Port", "FR"), bank("Volksbank Beispielland", "DE"), bank("Volksbank Wien", "AT"), bank("Hafenbank", "DE"), bank("Scalable Capital", "DE"))
    private fun names(find: String) = findBanks(list, find, "DE").map { it.name }

    @Test
    fun `banks of the home country come first`() = assertEquals(listOf("Volksbank Beispielland", "Volksbank Wien"), names("volksbank"))

    @Test
    fun `every word has to be in the name, in any order`() = assertEquals(listOf("Volksbank Beispielland"), names(" land volks "))

    @Test
    fun `a name that begins with the search stands before one that only holds it`() =
        assertEquals("Bank am Markt", findBanks(listOf(bank("Hafenbank", "DE"), bank("Bank am Markt", "DE")), "bank", "DE").first().name)

    @Test
    fun `an empty search lists every bank with a way in`() = assertEquals(4, names("").size)

    @Test
    fun `a bank without a way in is only offered as a file`() {
        assertEquals(emptyList<String>(), names("scal"))
        assertEquals(listOf(BankLimit.ScalableCapital), fileOnly("scal"))
    }

    private val many = List(300) { bank("Raiffeisenbank $it", "DE") }

    @Test
    fun `every bank is listed, however many there are`() = assertEquals("Zypernbank", findBanks(many + bank("Zypernbank", "CY"), "", "DE").last().name)

    @Test
    fun `a bank with exactly the name that was typed comes first from any country`() = assertEquals("AT", findBanks(many + bank("Raiffeisen", "AT"), "raiffeisen ", "DE").first().country)

    @Test
    fun `a picked country leaves only its banks`() = assertEquals(listOf("Volksbank Wien"), findBanks(list, "", "DE", "AT").map { it.name })

    @Test
    fun `the countries stand in the order of their names`() = assertEquals(listOf("AT" to "Austria", "FR" to "France", "DE" to "Germany"), countriesIn(list))
}
