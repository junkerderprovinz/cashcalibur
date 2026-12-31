package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class ReceiptsTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private val food = Place("Lebensmittel")
    private val care = Place("Gesundheit & Pflege", "Drogerie")
    private val bread = Item("Brot", 800, food)
    private val shampoo = Item("Shampoo", 495, care)
    private val shop = booking("1", "Markt", amount = -1295, category = "Lebensmittel")
    private val books = reply().copy(categories = listOf(Category(name = "Lebensmittel"), Category(name = "Gesundheit & Pflege"))).books()

    private fun reading(vararg items: Item, complete: Boolean = true) = Reading(items.sumOf { it.amount }, items = items.toList(), complete = complete)

    @Test
    fun `items of another category are found on a receipt that fits the booking`() =
        assertEquals(listOf(shampoo), books.othersOn(reading(bread, shampoo), shop))

    @Test
    fun `items stay together where the receipt was read in part, shows another sum or has nothing left for the booking`() {
        assertEquals(emptyList<Item>(), books.othersOn(reading(bread, shampoo, complete = false), shop))
        assertEquals(emptyList<Item>(), books.othersOn(reading(bread, shampoo), shop.copy(amount = -1300)))
        assertEquals(emptyList<Item>(), books.othersOn(reading(shampoo.copy(amount = 1295)), shop))
    }

    @Test
    fun `an item needs a category that is there`() =
        assertEquals(emptyList<Item>(), books.othersOn(reading(bread, shampoo.copy(place = Place("Garten"))), shop))

    @Test
    fun `a receipt says why there is nothing to split`() {
        fun why(r: Reading, amount: Long = -1295) = books.whyWhole(r, shop.copy(amount = amount)).plain()
        assertEquals("Auf dem Zettel stehen 48,00 €, gebucht sind 50,00 €. Deshalb kann ich das nicht aufteilen.", why(reading(bread, shampoo.copy(amount = 4000)), -5000))
        assertEquals("Alles auf dem Zettel gehört in eine andere Kategorie.", why(reading(shampoo.copy(amount = 1295))))
        assertEquals("Auf dem Zettel ist nichts, was woanders hingehört.", why(reading(bread.copy(amount = 1295))))
        assertEquals("Deine KI konnte nicht alles auf dem Zettel lesen.", why(reading(bread, complete = false)))
    }

    @Test
    fun `items of one place make one piece, and a discount lowers it`() {
        assertEquals(listOf(Piece("Gesundheit & Pflege", "Drogerie", 694)), piecesOf(listOf(shampoo, Item("Seife", 199, care))))
        assertEquals(listOf(Piece("Gesundheit & Pflege", "Drogerie", 395)), piecesOf(listOf(shampoo, Item("Rabatt", -100, care), Item("Pfand", -25, food))))
    }

    @Test
    fun `a booking can be divided while something is left for itself`() {
        assertEquals(345L, leftOver(shop, listOf("4,50", "5", "")))
        assertTrue(canDivide(shop, listOf("4,50", "5")))
        assertFalse(canDivide(shop, listOf("4,50", "")))
        assertFalse(canDivide(shop, listOf("12,95")))
        assertFalse(canDivide(shop, emptyList()))
    }

    @Test
    fun `a warranty usually lasts two years, or until the last day of a shorter month`() =
        assertEquals(listOf("2028-12-20", "2030-02-28"), listOf("2026-12-20", "2028-02-29").map(::usualEnd))

    @Test
    fun `a warranty names its year and whether it is over`() =
        assertEquals(listOf("Garantie bis 20. Dezember 2028", "Garantie war bis 21. Dezember 2026"), listOf("2028-12-20", "2026-12-21").map(::guaranteeSaid))

    @Test
    fun `a PDF is told by how it begins`() {
        assertTrue(isPdf("%PDF-1.7".encodeToByteArray()))
        assertFalse(isPdf(byteArrayOf(-1, -40, -1, -32)))
        assertFalse(isPdf(byteArrayOf()))
    }
}
