package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class FormatTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private fun read(vararg typed: Pair<String, String?>) = assertEquals(typed.toMap(), typed.associate { (text) -> text to toNumber(text)?.stripTrailingZeros()?.toPlainString() })

    @Test
    fun `a typed amount may have a comma or a dot before its cents`() =
        read("12,50" to "12.5", "12.50" to "12.5", "12.5" to "12.5", "12," to "12", "12." to "12", ",5" to "0.5", "1234.50" to "1234.5", "-12.50" to "-12.5")

    @Test
    fun `a typed amount may be grouped in threes`() =
        read("1.250" to "1250", "1.250,50" to "1250.5", "1.250.000" to "1250000", "1.234.567,89" to "1234567.89", "-1.250" to "-1250")

    @Test
    fun `a typed amount may be written the English way`() = read("1,250.50" to "1250.5", "1,234,567" to "1234567", "1,250" to "1.25")

    @Test
    fun `three digits after a dot are cents where they cannot be a group`() = read("0.500" to "0.5", "1234.500" to "1234.5")

    @Test
    fun `there is no amount where the marks make no sense`() = read("12.5.0" to null, "1.25,50" to null, "1,2,3" to null, "," to null, "-" to null)

    @Test
    fun `an empty field is zero`() = read("" to "0")

    @Test
    fun `an English amount has its dot before the cents`() {
        speak(Language.English)
        read("12.50" to "12.5", "1,250" to "1250", "1,250.50" to "1250.5", "1.250" to "1.25", "12,50" to "12.5")
        assertEquals(listOf("1250", "12.50"), listOf(asTyped(125_000), asTyped(1250)))
    }

    @Test
    fun `a typed amount becomes cents, unless it is beyond every account`() {
        assertEquals(listOf(1250L, -5L, null), listOf(toCents("12,50"), toCents("-0,05"), toCents("99999999999999999999")))
    }

    @Test
    fun `a dot in an interest rate is always the decimal mark`() =
        assertEquals(listOf(3.5, 3.5, 3.125, 3.125, 4.0), listOf("3.5", "3,5", "3.125", "3,125", "4").map(::toRate))

    @Test
    fun `an amount goes back into its field as it was typed`() = assertEquals(listOf("1500", "1500,50", "0,05"), listOf(150_000L, 150_050L, 5L).map(::asTyped))

    @Test
    fun `an amount is written as the language does it`() {
        assertEquals(listOf("1.234,50 €", "\u22121.234,50 €", "+5,00 €", "1.235 €", "5 €"), listOf(money(123_450), money(-123_450), signed(500), euros(123_450), exact(500)).map(String::plain))
        speak(Language.English)
        assertEquals(listOf("€1,234.50", "\u2212€1,234.50"), listOf(money(123_450), money(-123_450)))
    }

    @Test
    fun `a rounded nothing has no sign`() = assertEquals("0 €", euros(-30).plain())

    @Test
    fun `a price below one shows its first four digits`() = assertEquals(listOf("0,0001234 €", "12,30 €"), listOf(price(0.0001234), price(12.3)).map(String::plain))

    @Test
    fun `a covered amount shows no figure`() {
        Now.hide = true
        assertEquals("••• €", money(123_450).plain())
        assertTrue(hasAmount("1.234,50", 123_450))
    }

    @Test
    fun `an amount is found however it is written`() {
        val ways = listOf("1250", "1250,00", "1.250,00", "1.250", "1.250,00 €", "-1.250,00", "\u22121.250,00\u00a0€", "1250.00", "250,0")
        assertEquals(emptyList<String>(), ways.filterNot { hasAmount(it, -125_000) })
        assertEquals(emptyList<String>(), listOf("", "-", "€", "rewe", "1251", "e-bike").filter { hasAmount(it, 125_000) })
    }

    @Test
    fun `the sign and the name follow the main currency`() {
        assertEquals(listOf("€", "Euro"), listOf(currencySign(), currencyName()))
        Now.currency = "USD"
        assertEquals(listOf("$", "US-Dollar"), listOf(currencySign(), currencyName()))
    }

    @Test
    fun `a file never has a size of nothing`() = assertEquals(
        listOf("1 KB", "91 KB", "1000 KB", "1 MB", "4,4 MB", "312 MB"),
        listOf(120L, 90_112, 999_999, 1_000_000, 4_360_000, 312_000_000).map { fileSize(it).plain() },
    )

    @Test
    fun `a day that no calendar has is unknown`() = assertEquals(List(4) { "unbekannt" }, listOf(farMonth("10000-05"), farMonth(""), farDay("2027-03-99"), monthName("bald")))

    @Test
    fun `days close by have a name`() {
        assertEquals(listOf("heute", "morgen", "gestern"), listOf("2026-12-24", "2026-12-25", "2026-12-23").map { relativeDay(it).lowercase() })
        speak(Language.English)
        assertEquals("30 December 2026", farDay("2026-12-30"))
        assertFalse("2026" in shortDay("2026-12-30"))
        assertTrue("2025" in shortDay("2025-12-30"))
    }
}
