package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Coin
import cashcalibur.halleluja.design.data.Held
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class PricesTest {
    @Before
    fun german() {
        settle("2026-05-20")
        speak(Language.German)
    }

    private val now = LocalDateTime.of(2026, 5, 20, 15, 0).atZone(ZoneId.systemDefault()).toInstant()
    private fun before(minutes: Long) = now.minusSeconds(minutes * 60).toString()
    private fun books(bitcoin: Long = 0, ether: Long = 1) =
        reply().copy(coins = mapOf("BTC" to Coin("Bitcoin", 50_000.0, before(bitcoin * 60)), "ETH" to Coin("Ethereum", 2000.0, before(ether * 60)))).books()

    private fun wallet(vararg coins: Pair<String, Double>) = account(name = "Wallet").copy(kind = CRYPTO, coins = coins.map { (sign, n) -> Held(sign, n) })
    private fun Books.doubts(vararg wallets: Array<out Pair<String, Double>>) = doubts(wallets.map { wallet(*it) }, now.toEpochMilli())

    @Test
    fun `a wallet without a known price says so and claims no sum`() {
        assertEquals("unbekannt", books().worthText(wallet("SHIB" to 10.0)))
        assertEquals(listOf("Für SHIB fehlt der Kurs"), books().doubts(arrayOf("SHIB" to 10.0)))
    }

    @Test
    fun `a sum names the coins that are missing in it`() {
        val coins = arrayOf("BTC" to 0.5, "SHIB" to 10.0, "PEPE" to 1.0)
        assertEquals("25.000,00 €", books().worthText(wallet(*coins)).plain())
        assertEquals("25.000 €", books().worthText(wallet(*coins), ::euros).plain())
        assertEquals(listOf("Ohne SHIB und PEPE, dafür fehlt der Kurs"), books().doubts(coins))
        assertEquals(listOf("Ohne 3 Coins, dafür fehlt der Kurs"), books().doubts(coins, arrayOf("BONK" to 1.0, "PEPE" to 1.0)))
    }

    @Test
    fun `an empty wallet and one with fresh prices leave no doubt`() {
        assertEquals("0,00 €", books().worthText(wallet()).plain())
        assertEquals(emptyList<String>(), books().doubts(emptyArray(), arrayOf("BTC" to 1.0, "ETH" to 1.0)))
    }

    @Test
    fun `prices from hours ago are dated`() {
        val both = arrayOf("BTC" to 1.0, "ETH" to 1.0)
        assertEquals(listOf("Kurse von ETH zuletzt abgerufen gestern, 15:00"), books(ether = 24).doubts(both))
        assertEquals(listOf("Kurse zuletzt abgerufen gestern, 15:00"), books(bitcoin = 7, ether = 24).doubts(both))
        assertEquals(listOf("Kurse zuletzt abgerufen heute, 08:00"), books(bitcoin = 7).doubts(arrayOf("BTC" to 1.0)))
    }

    @Test
    fun `a moment gets vaguer the longer ago it was`() {
        val said = listOf(1L, 15, 180, 24 * 60, 5 * 24 * 60).map { ago(before(it), now.toEpochMilli()) }
        assertEquals(listOf("gerade eben", "vor 15 Minuten", "heute, 12:00", "gestern, 15:00", "am 15. Mai"), said)
        assertTrue(ago(before(-5), now.toEpochMilli()) == "gerade eben")
    }

    @Test
    fun `a price keeps the digits that make it one`() =
        assertEquals(listOf("0,0000085 €", "0,001235 €", "0,50 €", "1,23 €", "0,00 €"), listOf(0.0000085, 0.00123456, 0.5, 1.2345, 0.0).map { price(it).plain() })
}
