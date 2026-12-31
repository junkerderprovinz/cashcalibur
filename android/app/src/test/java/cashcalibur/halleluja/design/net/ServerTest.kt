package cashcalibur.halleluja.design.net

import cashcalibur.halleluja.design.data.Contract
import java.time.Duration
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonObject
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import mockwebserver3.SocketEffect
import okhttp3.RequestBody.Companion.toRequestBody
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class Drawer(var text: String? = null) : Shelf {
    override fun read() = text
    override fun write(text: String?) {
        this.text = text
    }
}

private fun json(body: String, code: Int = 200) = MockResponse.Builder().code(code).addHeader("content-type", "application/json").body(body)

class ServerTest {
    private val web = MockWebServer()
    private val drawer = Drawer()
    private lateinit var server: Server

    @get:Rule
    val folder = TemporaryFolder()

    @Before
    fun start() {
        web.start()
        server = Server(web.url("/"), Cookies(web.url("/"), drawer), null) { "de-DE" }
    }

    @After
    fun stop() = web.close()

    private fun refused(run: suspend () -> Unit): Refused = runBlocking {
        try {
            run()
        } catch (e: Refused) {
            return@runBlocking e
        }
        error("nothing was refused")
    }

    @Test
    fun `an address in the home network goes without a certificate`() {
        val read = listOf("192.168.1.20:4480", "tower:4480", "tower.local", "money.example.com", "http://money.example.com/", "8.8.8.8").map { addressFrom(it).toString() }
        assertEquals(listOf("http://192.168.1.20:4480/", "http://tower:4480/", "http://tower.local/", "https://money.example.com/", "http://money.example.com/", "https://8.8.8.8/"), read)
    }

    @Test
    fun `a host is told apart from one that only the own network knows`() {
        for (host in listOf("192.168.1.5", "tower", "10.1.2.3", "172.20.0.2", "100.64.0.7", "169.254.3.4", "::1", "fd00::1", "fe80::1", "money.local", "money.home.arpa", "money.fritz.box", "money.internal")) assertTrue(host, isAtHome(host))
        for (host in listOf("money.example.com", "8.8.8.8", "10.example.com", "192.168.1.5.example.com", "172.32.0.1", "2606:4700::1111")) assertFalse(host, isAtHome(host))
    }

    @Test
    fun `an address copied from the browser leads to its server`() = assertEquals("https://money.example.com:8443/", addressFrom("https://money.example.com:8443/api?x=1#top").toString())

    @Test
    fun `what is no address leads nowhere`() = assertEquals(emptyList<String>(), listOf("", "  ", "my server", "ftp://tower", "http://").mapNotNull { addressFrom(it)?.toString() })

    @Test
    fun `a request says which revision is known and in which language to answer`() = runBlocking {
        web.enqueue(json("{\"ok\":true}").build())
        server.ask("POST", "do", command("undo", "id" to "7", "left" to null), 26)
        val sent = web.takeRequest()
        assertEquals("/api/do", sent.url.encodedPath)
        assertEquals("de-DE", sent.headers["Accept-Language"])
        assertEquals("""{"do":"undo","id":"7","since":26}""", sent.body?.utf8())
    }

    @Test
    fun `a session that is just being renewed is asked for once more`() = runBlocking {
        web.enqueue(json("{\"error\":\"signed_out\"}", 401).build())
        web.enqueue(json("{\"rev\":3}").build())
        assertEquals(JsonPrimitive(3), server.ask("GET", "state").jsonObject["rev"])
    }

    @Test
    fun `a refusal comes with what it asks for`() {
        web.enqueue(json("{\"error\":\"signInAgain\",\"askPassword\":true,\"retryAfter\":12}", 403).build())
        val e = refused { server.ask("POST", "backup") }
        assertEquals(listOf("signInAgain", true, 12), listOf(e.code, e.askPassword, e.retryAfter))
    }

    @Test
    fun `the page of a proxy counts as out of reach`() {
        web.enqueue(MockResponse.Builder().addHeader("content-type", "text/html").body("<html>").build())
        assertEquals(Refused.OFFLINE, refused { server.ask("GET", "state") }.code)
        web.enqueue(MockResponse.Builder().code(502).body("Bad Gateway").build())
        assertEquals(Refused.OFFLINE, refused { server.ask("GET", "state") }.code)
    }

    @Test
    fun `an answer that ends in an error is refused`() {
        web.enqueue(json("  {\"error\":\"ki_silent\"}").build())
        assertEquals("ki_silent", refused { server.ask("POST", "ki/ask") }.code)
    }

    @Test
    fun `the same press keeps its id until it is answered`() = runBlocking {
        web.enqueue(MockResponse.Builder().onResponseStart(SocketEffect.CloseSocket()).build())
        refused { server.ask("POST", "do", JsonObject(emptyMap())) }
        repeat(2) { web.enqueue(json("{}").build()) }
        server.ask("POST", "do", JsonObject(emptyMap()))
        server.ask("POST", "do", JsonObject(emptyMap()))
        val ids = List(web.requestCount) { web.takeRequest().headers["Idempotency-Key"] }
        assertEquals(1, ids.dropLast(1).toSet().size)
        assertNotEquals(ids[ids.size - 2], ids.last())
    }

    @Test
    fun `the sign-in lasts over a start and goes when it is forgotten`() = runBlocking {
        web.enqueue(json("{}").addHeader("set-cookie", "cashcalibur=abc; Path=/; Max-Age=600; HttpOnly").addHeader("set-cookie", "cashcalibur-step=x; Path=/").build())
        server.ask("POST", "signin/v1/login")
        assertTrue(drawer.text!!.startsWith("cashcalibur=abc"))
        assertTrue("cashcalibur-step" !in drawer.text!!)
        val next = Server(web.url("/"), Cookies(web.url("/"), drawer), null) { "en" }
        repeat(2) { web.enqueue(json("{}").build()) }
        next.ask("GET", "state")
        web.takeRequest()
        assertEquals("cashcalibur=abc", web.takeRequest().headers["Cookie"])
        next.forget()
        next.ask("GET", "state")
        assertNull(web.takeRequest().headers["Cookie"])
        assertNull(drawer.text)
    }

    @Test
    fun `a large file goes straight to the disk`() = runBlocking {
        web.enqueue(MockResponse.Builder().addHeader("content-disposition", "attachment; filename=\"all.zip\"").body("x".repeat(100_000)).build())
        assertEquals("all.zip", server.fetch("backup", "POST", folder.root.resolve("copy")))
        assertEquals(100_000, folder.root.resolve("copy").length())
    }

    @Test
    fun `a file that breaks off is refused`() {
        web.enqueue(MockResponse.Builder().body("x".repeat(100_000)).onResponseBody(SocketEffect.CloseSocket()).build())
        assertEquals(Refused.OFFLINE, refused { server.fetch("backup", "POST", folder.root.resolve("copy")) }.code)
    }

    @Test
    fun `only what takes long is waited for`() = runBlocking {
        val hasty = Server(web.url("/"), Cookies(web.url("/"), drawer), null, Duration.ofMillis(200)) { "en" }
        fun late() = web.enqueue(json("{\"ok\":true}").headersDelay(600, TimeUnit.MILLISECONDS).build())
        late()
        assertEquals(Refused.OFFLINE, refused { hasty.ask("GET", "state") }.code)
        late()
        assertEquals("{\"ok\":true}", hasty.ask("POST", "backups/1/restore", patient = true).toString())
        late()
        assertEquals("{\"ok\":true}", hasty.upload("POST", "backups/restore", "x".toRequestBody(), "x", patient = true).toString())
        late()
        hasty.fetch("backup", "POST", folder.root.resolve("copy"))
        assertEquals("{\"ok\":true}", folder.root.resolve("copy").readText())
    }

    @Test
    fun `plain values become JSON`() {
        assertEquals("""{"do":"x","list":[1,"a",true],"map":{"on":false}}""", command("x", "list" to listOf(1, "a", true), "map" to mapOf("on" to false)).toString())
        try {
            jsonOf(Any())
            fail()
        } catch (e: IllegalStateException) {
            // A type without a place in JSON is a slip in the app.
        }
    }

    @Test
    fun `what is as the app takes it for granted is written all the same`() {
        val said = WIRE.encodeToJsonElement(Contract("7", "Rent", 90_000, day = 1)).jsonObject
        assertEquals(JsonPrimitive(1), said["day"])
        assertFalse("until" in said)
    }
}
