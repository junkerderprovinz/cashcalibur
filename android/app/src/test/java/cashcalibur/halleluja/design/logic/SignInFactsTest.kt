package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Encryption
import cashcalibur.halleluja.design.data.HeldPasskey
import cashcalibur.halleluja.design.data.OpenSession
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class SignInFactsTest {
    @Before
    fun english() = speak(Language.English)

    @Test
    fun `a device is named after its browser and its system`() {
        assertEquals("Firefox on Windows", deviceOf("Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0"))
        assertEquals("Edge on Windows", deviceOf("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/138.0.0.0 Safari/537.36 Edg/138.0.0.0"))
        assertEquals("Chrome on Android", deviceOf("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/138.0.0.0 Mobile Safari/537.36"))
        assertEquals("Safari on iOS", deviceOf("Mozilla/5.0 (iPhone; CPU iPhone OS 18_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Mobile/15E148 Safari/604.1"))
        assertEquals("CashCalibur on Android", deviceOf("okhttp/5.5.1"))
        assertEquals("Linux", deviceOf("curl on Linux"))
        assertEquals("Unknown device", deviceOf(""))
    }

    @Test
    fun `phones are told from computers`() {
        assertTrue(isPhone("okhttp/5.5.1"))
        assertFalse(isPhone("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605.1.15"))
    }

    @Test
    fun `a session tells how and from where somebody signed in`() {
        val s = OpenSession("1", seen = "2026-12-24T12:00:00Z", from = "192.168.1.7")
        val seen = "last seen ${moment(s.lastSeen)}"
        assertEquals("Password \u00b7 from 192.168.1.7 \u00b7 $seen", sessionLine(s))
        assertEquals("Passkey \u00b7 $seen", sessionLine(s.copy(via = "passkey", from = null)))
    }

    @Test
    fun `a passkey tells where it works`() {
        val p = HeldPasskey("1", created = "2026-12-24T12:00:00Z", rpID = "money.example.com", synced = true)
        assertEquals("Never used \u00b7 only works at money.example.com \u00b7 synced across your devices", passkeyLine(p))
        assertEquals("Last used ${moment(p.added)} \u00b7 works at this address", passkeyLine(p.copy(used = p.created, here = true, synced = false)))
    }

    @Test
    fun `codes are known by their length before they are sent`() {
        assertTrue(isAppCode(" 123456 "))
        assertFalse(isAppCode("12345"))
        assertTrue(isAnyCode("ABCDE-FGHIJ"))
        assertTrue(isAnyCode("ABCDE FGHIJ KLMNO PQRST"))
        assertFalse(isAnyCode("ABCDEFG"))
        assertEquals("JBSW Y3DP EH", inFours("JBSWY3DPEH"))
    }

    @Test
    fun `only a sealed key counts as safe`() {
        assertTrue(guardOf(Encryption(sealed = true), locked = true).safe)
        assertFalse(guardOf(Encryption(sealed = true, readable = true), locked = true).safe)
        assertEquals("Sign out and in again once, and CashCalibur encrypts everything with your password.", guardOf(Encryption(), locked = true).line)
        assertEquals("Set a password and CashCalibur encrypts everything it keeps.", guardOf(Encryption(), locked = false).line)
    }
}
