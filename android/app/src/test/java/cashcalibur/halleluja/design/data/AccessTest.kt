package cashcalibur.halleluja.design.data

import cashcalibur.halleluja.design.Memory
import cashcalibur.halleluja.design.net.Cookies
import cashcalibur.halleluja.design.net.Drawer
import cashcalibur.halleluja.design.net.Server
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import mockwebserver3.Dispatcher
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import mockwebserver3.RecordedRequest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class AccessTest {
    private val web = MockWebServer()
    private val asked = mutableListOf<String>()

    /** What the server answers to a method and a path beside the state. */
    private val answers = mutableMapOf<String, () -> MockResponse>()
    private var state: () -> MockResponse = { said(WIRE.encodeToString(reply(person = Me("1", "Jane", owner = true)))) }

    private fun said(body: String, code: Int = 200) = MockResponse.Builder().code(code).addHeader("content-type", "application/json").body(body).build()

    @Before
    fun start() {
        speak(Language.English)
        web.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse {
                val path = request.url.encodedPath.removePrefix("/api/")
                if (path == "state") return state()
                asked += "${request.method} $path ${request.body?.utf8().orEmpty()}".trim()
                return answers["${request.method} $path"]?.invoke() ?: said("""{"error":"not_found"}""", 404)
            }
        }
        web.start()
    }

    @After
    fun stop() = web.close()

    private fun visit(block: suspend CoroutineScope.(Session) -> Unit) = runBlocking {
        val life = CoroutineScope(coroutineContext + Job())
        val address = web.url("/")
        val session = Session(Server(address, Cookies(address, Drawer()), null) { "en" }, Memory(), life, life.coroutineContext)
        session.sync()
        block(session)
        session.end()
        life.cancel()
    }

    @Test
    fun `an open server only tells about its encryption`() = visit { session ->
        answers["GET signin/v1/options"] = { said("""{"open":true,"minPassword":8}""") }
        answers["GET signin/v1/me"] = { said("""{"password":false}""") }
        answers["GET encryption"] = { said("""{"sealed":false,"codes":0}""") }
        val facts = session.access.facts()
        assertEquals(LockFacts(SignedIn(), 8, encryption = Encryption()), facts)
        assertEquals(3, asked.size)
    }

    @Test
    fun `a changed password is remembered for the new key and a first one is not`() = visit { session ->
        answers["PUT signin/v1/me/password"] = { said("""{"short":true}""") }
        assertEquals(true, session.access.setPassword("new", null))
        assertNull(session.access.changed)
        session.access.setPassword("newer", "new")
        assertEquals("newer" to "new", session.access.changed?.let { it.password to it.old })
        assertEquals(listOf("""PUT signin/v1/me/password {"next":"new"}""", """PUT signin/v1/me/password {"current":"new","next":"newer"}"""), asked)
        assertEquals(2, session.access.changes)
    }

    @Test
    fun `somebody who closes the question keeps the password`() = visit { session ->
        answers["DELETE signin/v1/me/password"] = { said("""{"error":"signInAgain","askPassword":true}""", 403) }
        answers["GET signin/v1/me"] = { said("""{"password":true,"fresh":false}""") }
        val gone = async { session.access.removePassword("old") }
        while (session.access.question == null) yield()
        session.access.question!!.cancel()
        assertFalse(gone.await())
        assertEquals(0, session.access.changes)
    }

    @Test
    fun `an owner with codes left gets none with the second factor`() = visit { session ->
        answers["POST signin/v1/me/totp/confirm"] = { said("""{"codes":[]}""") }
        assertEquals(emptyList<String>(), session.access.turnFactorOn(" 123456 "))
        assertEquals("""POST signin/v1/me/totp/confirm {"code":"123456"}""", asked.single())
    }

    @Test
    fun `a new key is waited for while the server is closed`() = visit { session ->
        var closed = 0
        var renewed = "2026-01-01T00:00:00Z"
        answers["GET encryption"] = { said("""{"sealed":true,"renewed":"$renewed"}""") }
        answers["POST encryption/renew"] = {
            closed = 2
            said("{}")
        }
        val open = state
        state = { if (closed > 0) said("""{"error":"renewing"}""", 503).also { if (--closed == 0) renewed = "2026-12-24T00:00:00Z" } else open() }
        session.open(Sheet.Codes(had = true, renewable = true))
        assertEquals(true, session.access.renew(Changed("new", "old")))
        assertNull(session.view.sheet)
        assertTrue("""POST encryption/renew {"password":"new","old":"old"}""" in asked)
    }

    @Test
    fun `a key that stayed the same counts as failed`() = visit { session ->
        answers["GET encryption"] = { said("""{"sealed":true,"renewed":"2026-01-01T00:00:00Z"}""") }
        answers["POST encryption/renew"] = { said("{}") }
        assertEquals(false, session.access.renew(Changed("new", "old")))
    }

    @Test
    fun `a refusal reaches the window in the words of the sign-in`() = visit { session ->
        answers["DELETE signin/v1/me/totp"] = { said("""{"error":"wrongCode"}""", 403) }
        assertNull(session.attempt({ "said: ${it.code}" }) { session.access.turnFactorOff("123456") })
        assertEquals("said: wrongCode", session.toasts.said?.text)
    }
}
