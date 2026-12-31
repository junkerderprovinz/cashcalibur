package cashcalibur.halleluja.design.data

import cashcalibur.halleluja.design.Memory
import cashcalibur.halleluja.design.asset
import cashcalibur.halleluja.design.net.Drawer
import cashcalibur.halleluja.design.words.Language
import cashcalibur.halleluja.design.words.t
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.test.StandardTestDispatcher
import okhttp3.HttpUrl.Companion.toHttpUrl
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Test

class PhoneTest {
    private val keep = Memory()
    private val drawer = Drawer()
    private var spoken = "de"

    private fun phone() = Phone(keep, drawer, CoroutineScope(StandardTestDispatcher() + Job()), ::asset) { spoken }

    @Test
    fun `the look and the head are still there after a start`() {
        phone().apply {
            look = look.copy(accent = "#1D99F3", theme = Theme.Light)
            head = Head.Glass
            lock = true
        }
        assertEquals(listOf("#1D99F3", Theme.Light, Head.Glass, true), phone().run { listOf(look.accent, look.theme, head, lock) })
    }

    @Test
    fun `a look nobody can read is the one to start with`() {
        keep["look"] = "{broken"
        assertEquals(Look(), phone().look)
    }

    @Test
    fun `the words follow the phone until somebody picks a language`() {
        val phone = phone()
        assertEquals("Weiter", t("Continue"))
        spoken = "en"
        phone.speak()
        assertEquals("Continue", t("Continue"))
        phone.language = Language.German
        phone.speak()
        assertEquals("Weiter", t("Continue"))
    }

    @Test
    fun `the page is only drawn anew when the language changes`() {
        val phone = phone()
        val turn = phone.turn
        phone.speak()
        assertEquals(turn, phone.turn)
        spoken = "en"
        phone.speak()
        assertEquals(turn + 1, phone.turn)
    }

    @Test
    fun `the server is known after a start with what was trusted there`() {
        phone().join("https://tower:4480/".toHttpUrl(), "AA:BB")
        assertEquals("https://tower:4480/", phone().session?.server?.address.toString())
        assertEquals("AA:BB", keep["pin"])
    }

    @Test
    fun `another server never gets the sign-in of the one before`() {
        drawer.text = "cashcalibur=abc; path=/"
        keep["address"] = "http://tower/"
        val phone = phone()
        phone.join("http://tower/".toHttpUrl())
        assertNotNull(drawer.text)
        phone.join("http://castle/".toHttpUrl())
        assertNull(drawer.text)
    }

    @Test
    fun `leaving a server forgets it`() {
        val phone = phone()
        phone.join("http://tower/".toHttpUrl())
        phone.part()
        assertSame(null, phone.session)
        assertNull(phone().session)
    }
}
