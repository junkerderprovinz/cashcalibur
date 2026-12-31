package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.asset
import cashcalibur.halleluja.design.data.Bank
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import cashcalibur.halleluja.design.words.sentence
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class WaysTest {
    @Before
    fun start() = speak(Language.German)

    @Test
    fun `each route says where its banks are once it is picked`() {
        val places = mapOf(
            Route.SimpleFin to "USA.*Kanada", Route.LunchFlow to "Amerika.*Großbritannien.*Asien", Route.SnapTrade to "Depot", Route.Akahu to "Neuseeland",
            Route.Pluggy to "Brasilien", Route.Up to "Australien", Route.Monobank to "Ukraine",
        )
        for (route in Route.entries) assertTrue(route.said, Regex(places.getValue(route)).containsMatchIn(route.said))
    }

    @Test
    fun `whatever opens an access is a secret field`() {
        speak(Language.English)
        for (field in Route.entries.flatMap { it.fields }) assertEquals(field.label, Regex("token|key|secret", RegexOption.IGNORE_CASE).containsMatchIn(field.label), field.secret)
    }

    @Test
    fun `every way and every exchange has its mark`() {
        val looks = BankLooks(asset("looks.json"), Catalog(asset("catalog.json")))
        for (id in Route.entries.map { it.id } + "enable" + "fints") assertTrue(id, "way-$id" in looks.brands)
        for (x in looks.exchanges) assertTrue(x.id, "exchange-${x.id}" in looks.brands)
    }

    @Test
    fun `a bank says how it is reached and what is wrong with it`() {
        val bank = Bank("Hafenbank", via = "kraken")
        val books = Books(reply().copy(accounts = listOf(account().copy(bank = "Hafenbank", connected = true))))
        assertEquals("1 Konto über einen API-Key, Stand noch nie", books.statusOf(bank))
        assertEquals(sentence("pin_wrong"), books.statusOf(bank.copy(trouble = "pin_wrong")))
        assertEquals("Monobank" to "SimpleFIN", viaOf(bank.copy(via = "monobank"), alone = true).takeLast(8) to viaOf(bank.copy(via = "simplefin"), alone = false))
    }
}
