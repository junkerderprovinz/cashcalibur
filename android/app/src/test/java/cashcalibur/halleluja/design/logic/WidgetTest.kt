package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.EARNED
import cashcalibur.halleluja.design.SALARY
import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Period
import cashcalibur.halleluja.design.data.WidgetPrefs
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import kotlinx.serialization.encodeToString
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

class WidgetTest {
    @Before
    fun start() {
        settle()
        speak(Language.English)
    }

    private val known = reply().copy(
        accounts = listOf(account("1", balance = 50_000), account("2", "Urlaub", 120_000).copy(kind = "sparen")),
        categories = listOf(EARNED),
        bookings = listOf(
            booking("4", "Markt", "2026-12-24", -4_000),
            booking("3", "Kiosk", "2026-12-02", -1_000).copy(account = "2"),
            booking("2", "Gehalt", "2026-12-01", 200_000, EARNED.name),
            booking("1", "Markt", "2026-11-30", -9_900),
        ),
        upcoming = listOf(SALARY),
    )

    private fun shown(prefs: WidgetPrefs, balance: Long = 50_000) =
        known.copy(accounts = known.accounts.map { if (it.id == "1") it.copy(balance = balance) else it }).books().glance(prefs).run { listOf(label, value, spent, earned).map(String::plain) }

    @Test
    fun `it shows what is left and what the running month came to`() {
        assertEquals(listOf("Left to spend until 28 December", "€500.00", "€50", "€2,000"), shown(WidgetPrefs()))
        assertEquals("Spending in December", known.books().glance(WidgetPrefs()).spentLabel)
        assertEquals("Income in December", known.books().glance(WidgetPrefs()).earnedLabel)
    }

    @Test
    fun `a shortfall is named and shown without a sign`() {
        assertEquals(listOf("Until 28 December you're short by", "€20.00"), shown(WidgetPrefs(), -2_000).take(2))
    }

    private fun labels(prefs: WidgetPrefs, width: Int, balance: Long = 50_000) =
        known.copy(accounts = known.accounts.map { if (it.id == "1") it.copy(balance = balance) else it }).books().glance(prefs).fitted(width).run { listOf(label, spentLabel, earnedLabel) }

    @Test
    fun `the labels get shorter with the widget`() {
        assertEquals(listOf("Left to spend until 28 December", "Spending in December", "Income in December"), labels(WidgetPrefs(), 360))
        assertEquals(listOf("Left to spend until 28 December", "Spending", "Income"), labels(WidgetPrefs(), 266))
        assertEquals(listOf("Left to spend", "Spending", "Income"), labels(WidgetPrefs(), 172))
        assertEquals("Short by", labels(WidgetPrefs(), 172, -2_000).first())
        assertEquals("Urlaub", labels(WidgetPrefs(shows = "2"), 172).first())
        assertEquals("Everything", labels(WidgetPrefs(shows = "all"), 172).first())
    }

    @Test
    fun `it comes back as it was written down`() {
        val glance = known.books().glance(WidgetPrefs())
        assertEquals(glance, glanceOf(WIRE.encodeToString(glance)))
    }

    @Test
    fun `figures another version wrote down count as none`() {
        assertEquals(null, glanceOf("""{"label":"Left to spend","value":"€5"}"""))
    }

    @Test
    fun `one account counts only what was booked on it`() {
        assertEquals(listOf("Urlaub", "€1,200.00", "€10", "€0"), shown(WidgetPrefs(shows = "2")))
    }

    @Test
    fun `everything together adds up all accounts`() {
        assertEquals(listOf("Everything together", "€1,700.00"), shown(WidgetPrefs(shows = "all")).take(2))
    }

    @Test
    fun `an account that is gone makes room for what is left`() {
        assertEquals("€500.00", shown(WidgetPrefs(shows = "9"))[1])
    }

    @Test
    fun `an own span without days is the running month`() {
        assertEquals("€50", shown(WidgetPrefs(period = Period("own")))[2])
        assertEquals("€99", shown(WidgetPrefs(period = Period("own", "2026-11-01", "2026-11-30")))[2])
    }

    @Test
    fun `hidden amounts keep their currency`() {
        assertEquals(listOf("Left to spend until 28 December", "€•••", "€•••", "€•••"), shown(WidgetPrefs(hide = true)))
    }
}
