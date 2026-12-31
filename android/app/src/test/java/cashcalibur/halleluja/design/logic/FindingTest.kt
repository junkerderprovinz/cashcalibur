package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.asset
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class FindingTest {
    private val catalog = Catalog(asset("catalog.json"))

    @Before
    fun words() = speak(Language.English)

    @Test
    fun `words are split at the comma and kept once`() {
        assertEquals(listOf("Bakery", "bread", "rolls"), allWords(listOf("Bakery"), " bread, BAKERY,, rolls,Bread "))
        assertEquals(listOf("Bakery"), allWords(listOf("Bakery"), "  "))
    }

    @Test
    fun `a picture is found by its name in both languages and without accents`() {
        val bike = catalog.pictures.first { it.name == "Fahrrad" }.art
        assertTrue(catalog.find("fahrrad").any { it.art == bike })
        assertTrue(catalog.find("Bicyc").any { it.art == bike })
        assertEquals("cafe", plain("Café"))
        assertEquals(emptyList<Drawing>(), catalog.find("qwertz"))
    }

    @Test
    fun `the search goes through the given pictures first and then the others`() {
        val few = catalog.pictures.take(2)
        val found = catalog.find("a", few)
        assertTrue(found.size > few.size)
        assertFalse(catalog.pictures.last() in found)
    }

    @Test
    fun `a name brings a picture along`() {
        assertEquals("auto", catalog.guess("Neues Auto"))
        assertNull(catalog.guess("Qwertz"))
        assertNull(catalog.guess(""))
    }

    @Test
    fun `a picture knows its group`() {
        val (group, list) = catalog.reserve.first()
        assertEquals(group, catalog.groupOf(list.first().art))
        assertNull(catalog.groupOf(null))
    }
}
