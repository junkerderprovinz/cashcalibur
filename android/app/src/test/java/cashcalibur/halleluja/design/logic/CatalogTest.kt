package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.asset
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.reply
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CatalogTest {
    private val catalog = Catalog(asset("catalog.json"))

    @Test
    fun `picked categories stand before the last one`() {
        val plain = catalog.firstWith(emptySet()).map { it.name }
        val more = catalog.firstWith(setOf("Kinder")).map { it.name }
        assertEquals(plain, more - "Kinder")
        assertEquals(catalog.base.last().name, more[more.indexOf("Kinder") + 1])
    }

    @Test
    fun `income starts as money that comes in`() = assertEquals(Kind.In, catalog.firstWith(emptySet()).find { it.name == INCOME }?.kind)

    @Test
    fun `subcategories bring their pictures along`() = assertTrue(catalog.firstWith(emptySet()).flatMap { it.subs }.all { it.art != null })

    @Test
    fun `a booking takes its own picture first and else what its note names`() {
        val books = Books(reply())
        assertEquals("sofa", catalog.pictureOf(booking("1", "Laden").copy(art = "sofa", note = "Fahrrad"), books))
        val bike = catalog.pictures.first { it.name == "Fahrrad" }.art
        assertEquals(bike, catalog.pictureOf(booking("1", "Laden").copy(note = "neues Fahrrad"), books))
        assertNull(catalog.pictureOf(booking("1", "Laden"), books))
    }

    @Test
    fun `only a plain name leads to a picture`() {
        assertEquals("kat/weich-s-fussball.webp", pathOf("s-fussball"))
        assertNull(pathOf("../../state"))
        assertNull(pathOf(null))
    }
}
