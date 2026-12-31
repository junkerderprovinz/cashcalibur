package cashcalibur.halleluja.design.data

import cashcalibur.halleluja.design.Memory
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.logic.Filter
import cashcalibur.halleluja.design.net.Cookies
import cashcalibur.halleluja.design.net.Done
import cashcalibur.halleluja.design.net.Drawer
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.Server
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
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

private fun said(body: String, code: Int = 200) = MockResponse.Builder().code(code).addHeader("content-type", "application/json").body(body).build()
private fun said(state: Reply) = said(WIRE.encodeToString(state))
private fun done(state: Reply, undo: String? = null) = said(WIRE.encodeToString(Done(JsonPrimitive("ok"), undo, state)))
private fun no(code: String, status: Int = 409, more: String = "") = said("{\"error\":\"$code\"$more}", status)

private val JANE = Me("1", "Jane")
private val MARA = Me("2", "Mara", owner = false)

class SessionTest {
    private val web = MockWebServer()
    private val asked = mutableListOf<String>()

    /** What the server answers to a path. */
    private var answers: (RecordedRequest) -> MockResponse = { said(reply(26, JANE).copy(bookings = listOf(booking("1", "Markt")))) }
    private val keep = Memory()

    @Before
    fun start() {
        speak(Language.English)
        web.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse {
                val path = request.url.encodedPath.removePrefix("/api/") + (request.url.encodedQuery?.let { "?$it" } ?: "")
                synchronized(asked) { asked += path }
                return answers(request)
            }
        }
        web.start()
    }

    @After
    fun stop() = web.close()

    private fun with(run: suspend CoroutineScope.(Session) -> Unit) = runBlocking {
        val life = CoroutineScope(coroutineContext + Job())
        val session = Session(Server(web.url("/"), Cookies(web.url("/"), Drawer()), null) { "en" }, keep, life, life.coroutineContext)
        run(session)
        session.end()
        life.cancel()
    }

    private fun RecordedRequest.goesTo(path: String) = url.encodedPath == "/api/$path"

    @Test
    fun `what the server knows opens the app`() = with { session ->
        assertEquals(Stage.Loading, session.stage)
        session.sync()
        assertEquals(Stage.Ready to listOf("Markt"), session.stage to session.books.data.bookings.map { it.name })
        session.sync()
        assertEquals(listOf("state?since=0", "state?since=26"), asked)
    }

    @Test
    fun `each refusal leads to its own screen`() {
        for ((code, stage) in mapOf("signed_out" to Stage.Locked, "start_locked" to Stage.Moved, "renewing" to Stage.Renewing, "host_unknown" to Stage.Stranger, "internal" to Stage.Offline)) {
            answers = { no(code) }
            with { session ->
                session.sync()
                assertEquals(code, stage, session.stage)
            }
        }
    }

    @Test
    fun `an app that has something to show keeps it while the server is away`() = with { session ->
        session.sync()
        answers = { no("internal", 502) }
        session.sync()
        assertEquals(Stage.Ready, session.stage)
    }

    @Test
    fun `calls at the same time share one request`() = with { session ->
        listOf(async { session.sync() }, async { session.sync() }).forEach { it.await() }
        assertEquals(1, asked.size)
    }

    @Test
    fun `a change brings its answer and what takes it back`() = with { session ->
        session.sync()
        answers = { done(reply(27, JANE, full = false).copy(bookings = listOf(booking("1", "Supermarkt"))), undo = "u1") }
        assertEquals(JsonPrimitive("ok"), session.act(command("sort", "id" to "1")))
        session.sayDone("Changed")
        assertEquals(Said("Changed", "u1"), session.toasts.said)
        assertEquals(listOf("Supermarkt"), session.books.data.bookings.map { it.name })
        session.takeBack()
        assertNull(session.toasts.said)
    }

    @Test
    fun `an arrangement shows at once and goes back when it is refused`() = with { session ->
        session.sync()
        answers = { no("internal", 500) }
        val sent = async(start = CoroutineStart.UNDISPATCHED) { session.prefer(jsonOf(mapOf("dense" to true)) as JsonObject) }
        assertTrue(session.prefs.dense)
        assertFalse(sent.await())
        assertFalse(session.prefs.dense)
        assertTrue(session.toasts.said != null)
    }

    @Test
    fun `quick arrangements reach the server one after the other`() = with { session ->
        session.sync()
        val under = AtomicInteger()
        val together = AtomicInteger()
        answers = {
            together.accumulateAndGet(under.incrementAndGet(), ::maxOf)
            Thread.sleep(100)
            under.decrementAndGet()
            done(reply(27, JANE, full = false))
        }
        listOf("dense", "hide").map { async { session.prefer(jsonOf(mapOf(it to true)) as JsonObject) } }.forEach { it.await() }
        assertEquals(1, together.get())
    }

    @Test
    fun `another person starts with nothing of the one before`() = with { session ->
        session.sync()
        session.view.seek = "gift"
        answers = { said(reply(30, MARA).copy(bookings = listOf(booking("9", "Bäcker")))) }
        session.sync()
        assertEquals(listOf("Mara", "", listOf("Bäcker")), listOf(session.books.data.person.name, session.view.seek, session.books.data.bookings.map { it.name }))
        assertEquals("state?since=0", asked.last())
    }

    @Test
    fun `whoever signs in again goes on where they were`() = with { session ->
        session.sync()
        session.view.seek = "gift"
        answers = { no("signed_out") }
        session.sync()
        assertEquals(Stage.Locked, session.stage)
        answers = { said(reply(26, JANE)) }
        session.enter()
        assertEquals(Stage.Ready to "gift", session.stage to session.view.seek)
    }

    @Test
    fun `a sign-out reaches a server that was away before anything else is asked`() = with { session ->
        session.sync()
        answers = { no("internal", 502) }
        assertFalse(session.signOut())
        assertEquals("", session.books.data.person.id)
        asked.clear()
        answers = { if (it.goesTo("signin/v1/logout")) said("{}") else no("signed_out") }
        session.sync()
        assertEquals("signin/v1/logout", asked.first())
        assertEquals(Stage.Locked, session.stage)
        assertNull(keep["leaving"])
    }

    @Test
    fun `the filter follows a category that was renamed elsewhere`() = with { session ->
        answers = { said(reply(26, JANE).copy(categories = listOf(Category("c1", "Essen")))) }
        session.sync()
        session.view.listing = session.view.listing.copy(filter = Filter(category = "Essen"))
        answers = { said(reply(27, JANE).copy(categories = listOf(Category("c1", "Lebensmittel")))) }
        session.sync()
        assertEquals("Lebensmittel", session.view.listing.filter.category)
        answers = { said(reply(28, JANE)) }
        session.sync()
        assertNull(session.view.listing.filter.category)
    }

    @Test
    fun `a sign-in without a second factor opens the app`() = with { session ->
        answers = { if (it.goesTo("signin/v1/login")) said("{\"visitor\":{}}") else said(reply(1, JANE)) }
        assertFalse(session.access.signIn("secret"))
        assertEquals(Stage.Ready, session.stage)
        answers = { said("{\"step\":\"code\"}") }
        assertTrue(session.access.signIn("secret"))
    }

    @Test
    fun `a long pause is told in minutes`() = with { session ->
        answers = { no("throttled", 429, ",\"retryAfter\":130") }
        val e = try {
            session.access.signIn("x")
            null
        } catch (e: Refused) {
            e
        }
        assertEquals("throttledLong" to 3, e?.code to e?.retryAfter)
    }

    @Test
    fun `a sensitive change asks for the password and then goes through`() = with { session ->
        session.sync()
        var fresh = false
        answers = {
            when {
                it.goesTo("signin/v1/me") -> said("{\"fresh\":$fresh,\"twoFactor\":true}")
                it.goesTo("signin/v1/me/confirm") -> said("{}").also { fresh = true }
                fresh -> done(reply(27, JANE))
                else -> no("signInAgain", 403, ",\"askPassword\":true")
            }
        }
        val change = async { session.tellConfirmed(command("invite", "name" to "Mara")) }
        while (session.access.question == null) yield()
        val question = session.access.question!!
        assertTrue(question.code)
        session.access.answer(question, "secret", "123456")
        assertTrue(change.await())
        assertNull(session.access.question)
    }

    @Test
    fun `closing the question for the password leaves everything as it was`() = with { session ->
        session.sync()
        answers = { if (it.goesTo("signin/v1/me")) said("{\"fresh\":false}") else no("signInAgain", 403, ",\"askPassword\":true") }
        val change = async { session.tellConfirmed(command("invite", "name" to "Mara")) }
        while (session.access.question == null) yield()
        launch { session.access.question!!.cancel() }
        assertFalse(change.await())
        assertNull(session.toasts.said)
    }

    @Test
    fun `changes in turn run one after the other, also behind one that failed`() = with { session ->
        val order = mutableListOf<String>()
        val first = launch(start = CoroutineStart.UNDISPATCHED) {
            session.inTurn {
                yield()
                order += "first"
            }
        }
        val second = launch(start = CoroutineStart.UNDISPATCHED) { runCatching { session.inTurn { error("no") } } }
        val third = launch(start = CoroutineStart.UNDISPATCHED) { session.inTurn { order += "third" } }
        listOf(first, second, third).forEach { it.join() }
        assertEquals(listOf("first", "third"), order)
    }
}
