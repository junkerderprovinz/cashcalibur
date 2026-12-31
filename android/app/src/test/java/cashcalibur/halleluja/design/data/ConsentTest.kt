package cashcalibur.halleluja.design.data

import cashcalibur.halleluja.design.Memory
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ConsentTest {
    private val keep = Memory()
    private val server = FakeServer(keep).apply { state = state.copy(consent = "Hafenbank") }

    @Test
    fun `only the phone that went to the bank asks for the code`() = server.with { session ->
        assertNull(session.consent.bank)
        session.consent.leaving()
        assertEquals("Hafenbank", session.consent.bank)
    }

    @Test
    fun `the code is still asked for after the app was closed`() {
        server.with { it.consent.leaving() }
        server.with { assertEquals("Hafenbank", it.consent.bank) }
    }

    @Test
    fun `a code that fits brings the bank and ends the waiting`() = server.with { session ->
        session.consent.leaving()
        server.answers = {
            if (it == "POST enable/confirm") {
                server.state = server.state.copy(rev = 27, consent = null)
                server.said("""{"bank":"Hafenbank","known":"2"}""")
            } else {
                null
            }
        }
        assertNull(session.consent.confirm("123456"))
        assertEquals("""POST enable/confirm {"code":"123456"}""", server.asked.single())
        assertEquals(CameBack("Hafenbank", "2"), session.consent.cameBack)
        assertNull(session.consent.bank)
        assertNull(keep["to-bank"])
    }

    @Test
    fun `a wrong code can be typed again`() = server.with { session ->
        session.consent.leaving()
        server.answers = { if (it == "POST enable/confirm") server.no("confirmation_wrong") else null }
        assertEquals("confirmation_wrong", session.consent.confirm("000000"))
        assertEquals("Hafenbank", session.consent.bank)
    }

    @Test
    fun `a consent that has run out ends with the reason`() = server.with { session ->
        session.consent.leaving()
        server.answers = { if (it == "POST enable/confirm") server.no("authorization_failed") else null }
        assertNull(session.consent.confirm("123456"))
        assertEquals(CameBack(trouble = "authorization_failed"), session.consent.cameBack)
        assertNull(session.consent.bank)
    }

    @Test
    fun `whoever signs out leaves nothing waiting`() = server.with { session ->
        session.consent.leaving()
        session.signOut()
        assertNull(session.consent.bank)
        assertNull(keep["to-bank"])
    }
}
