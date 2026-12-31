package cashcalibur.halleluja.design.data

import cashcalibur.halleluja.design.Memory
import cashcalibur.halleluja.design.net.Cookies
import cashcalibur.halleluja.design.net.Done
import cashcalibur.halleluja.design.net.Drawer
import cashcalibur.halleluja.design.net.Server
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.reply
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import mockwebserver3.Dispatcher
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import mockwebserver3.RecordedRequest

/** A server that writes down what it is asked and gives the [answers] of a test. */
class FakeServer(private val keep: Memory = Memory()) {
    val asked = mutableListOf<String>()
    var state: Reply = reply(26, Me("1", "Jane"))

    /** What it says to a request such as "POST fints", or null for the state. */
    var answers: (String) -> MockResponse? = { null }

    fun done(result: JsonElement = JsonNull) = said(WIRE.encodeToString(Done(result, null, state)))
    fun no(code: String, status: Int = 409) = said("{\"error\":\"$code\"}", status)
    fun said(body: String, code: Int = 200): MockResponse = MockResponse.Builder().code(code).addHeader("content-type", "application/json").body(body).build()

    /** Runs a test with somebody signed in. */
    fun with(run: suspend CoroutineScope.(Session) -> Unit) = runBlocking {
        val web = MockWebServer()
        web.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse {
                val what = "${request.method} ${request.url.encodedPath.removePrefix("/api/")}"
                val body = request.body?.utf8().orEmpty()
                if (what != "GET state") synchronized(asked) { asked += "$what $body".trim() }
                return answers(what) ?: said(WIRE.encodeToString(state))
            }
        }
        web.start()
        val life = CoroutineScope(coroutineContext + Job())
        val session = Session(Server(web.url("/"), Cookies(web.url("/"), Drawer()), null) { "en" }, keep, life, life.coroutineContext)
        session.sync()
        run(session)
        session.end()
        life.cancel()
        web.close()
    }
}
