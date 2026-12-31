package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

class RefundsTest {
    @Before
    fun english() {
        settle()
        speak(Language.English)
    }

    @Test
    fun `a purchase is found by its name, its category in either language or its amount`() {
        val list = listOf(booking("1", "Shoe shop", amount = -4990, category = "Kleidung"), booking("2", "Rewe", category = "Lebensmittel"))
        assertEquals(listOf(listOf("1"), listOf("2"), listOf("2"), listOf("1"), listOf("1", "2")), listOf("SHOE", "groceries", "lebens", "49.90", " ").map { q -> list.about(q).map { it.id } })
    }
}
