package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.asset
import cashcalibur.halleluja.design.data.Account
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BankLooksTest {
    private val looks = BankLooks(asset("looks.json"), Catalog(asset("catalog.json")))

    private fun byHand(name: String, art: String? = null, sort: String? = null, bank: String? = null) = Account(id = "1", name = name, art = art, sort = sort, bank = bank)

    private fun same(names: List<String>, bank: String) {
        for (name in names) assertEquals(name, looks.lookOf(bank).mark, looks.lookOf(name).mark)
        assertNotNull(bank, looks.lookOf(bank).mark)
    }

    @Test
    fun `the branches of a group of banks share its mark`() {
        same(listOf("Kreissparkasse Köln", "SPARKASSE HANAU", "Nord-Ostsee Sparkasse"), "Sparkasse")
        same(listOf("VR Bank Nord", "Berliner Volksbank", "Dithmarscher Volks- und Raiffeisenbank"), "Volksbank")
        same(listOf("Raiffeisenbank Aidlingen", "Raiffeisen - meine Bank", "Raiffeisenbank 2"), "Raiffeisenbank")
    }

    @Test
    fun `a bank is known by the longer name the list of banks gives it`() {
        same(listOf("ING-DiBa", "ING Bank"), "ING")
        same(listOf("Commerzbank - GF comdirect"), "comdirect")
        same(listOf("Postbank Ndl der Deutsche Bank"), "Postbank")
    }

    @Test
    fun `a longer name is written out`() {
        assertNotNull(looks.lookOf("Trade Republic").word)
        assertNull(looks.lookOf("Trade Republic Bank").word)
    }

    @Test
    fun `a name that only sounds alike gets no mark`() {
        for (name in listOf("Aachener Bausparkasse", "Südtiroler Sparkasse Niederlassung München", "Ingolstädter Bank", "Meine Bank")) assertNull(name, looks.lookOf(name).mark)
    }

    @Test
    fun `an account named after a brand looks like it until somebody chooses a picture`() {
        for (name in listOf("PayPal", "Mein PayPal", "PayPal Freunde")) assertEquals(name, looks.lookOf("PayPal").mark, looks.lookOf(byHand(name)).mark)
        assertEquals(looks.lookOf("Bitpanda").mark, looks.lookOf(byHand("Bitpanda Wallet")).mark)
        assertFalse(looks.isPictured(byHand("PayPal", art = "karte-paypal", sort = "online")))
        assertTrue(looks.isPictured(byHand("PayPal", art = "t-katze", sort = "online")))
    }

    @Test
    fun `a name that is no brand keeps its picture`() {
        for (name in listOf("Kreditkarte", "Sparbuch", "Sparkassenplatz 3", "Volksbankweg", "Ingrid")) assertTrue(name, looks.isPictured(byHand(name)))
        assertEquals("z-bank", looks.artOf(byHand("Konto")))
        assertEquals("boerse", looks.artOf(byHand("Konto").copy(kind = CRYPTO)))
    }

    @Test
    fun `every account has something behind it`() {
        assertEquals(Backdrop(art = "wohnen"), looks.backdropOf(byHand("Haushaltskasse", art = "wohnen")))
        assertEquals(Backdrop(), looks.backdropOf(byHand("Giro", bank = "Meine Bank")))
        assertEquals(Backdrop(mark = looks.lookOf("PayPal").mark), looks.backdropOf(byHand("PayPal")))
    }

    @Test
    fun `every mark has its drawing`() {
        for ((name, brand) in looks.brands) {
            assertTrue(name, File("src/main/assets/glimstone/marks/$name.svg").exists())
            if (brand.lit) assertTrue(name, File("src/main/assets/glimstone/marks/$name-lit.svg").exists())
        }
        for (name in listOf("Sparkasse", "Kraken", "Bitcoin-Adresse")) assertTrue(name, looks.lookOf(name).mark in looks.brands)
    }

    @Test
    fun `a drawing asks for its ink with a colour to fall back on`() {
        for (file in File("src/main/assets/glimstone/marks").listFiles()!!) assertFalse(file.name, "var(--mark-ink,var(" in file.readText())
    }

    @Test
    fun `pictures that suit an account come first`() = assertEquals("boerse", looks.pictures.first().art)
}
