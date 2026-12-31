package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import java.net.URI
import okhttp3.HttpUrl.Companion.toHttpUrl
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

private const val LINK = "https://coin.example:8443/#/einladung/a1b2"

class InvitationTest {
    @Before
    fun german() = speak(Language.German)

    @Test
    fun `the link leads to the server of the app`() = assertEquals(LINK, linkOf("https://coin.example:8443/".toHttpUrl(), "a1b2"))

    @Test
    fun `the message greets by name and carries the link on its own`() {
        val message = Invitation("Mara", LINK)
        assertEquals("Einladung zu CashCalibur", message.title)
        assertTrue(message.text.startsWith("Hallo Mara, "))
        assertFalse(LINK in message.text)
    }

    @Test
    fun `a mail has no receiver yet and keeps text and link whole`() {
        val message = Invitation("Jörg & Mara", LINK)
        val mail = message.mail
        assertTrue(mail.startsWith("mailto:?subject="))
        assertFalse('+' in mail)
        val (subject, body) = URI(mail).schemeSpecificPart.removePrefix("?subject=").split("&body=")
        assertEquals("Einladung zu CashCalibur", subject)
        assertEquals("${message.text}\r\n\r\n$LINK", body)
    }
}
