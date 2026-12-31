package cashcalibur.halleluja.design.data

import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.jsonOf
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

private val NOTHING = JsonObject(emptyMap())

class FinTsTest {
    private val server = FakeServer()
    private val done = mutableListOf<String>()
    private val failed = mutableListOf<String>()
    private fun at(session: Session) = FinTsSignIn(session, done::add, failed::add)
    private fun asks(nr: Int, step: String, vararg more: Pair<String, Any?>) = server.done(jsonOf(mapOf("id" to "a", "nr" to nr, "step" to step) + more))
    private suspend fun until(what: () -> Boolean) = withTimeout(5000) { while (!what()) delay(5) }

    @Test
    fun `a new bank gets the login, and its address only where that is not known`() {
        val bank = FinTsBank("12030000", "Hafenbank", address = true)
        assertEquals("""{"name":"Hafenbank","fields":{"bank":"12030000","login":"jane","pin":" 1 "}}""", signInAt(bank, " jane ", " 1 ", "").toString())
        assertEquals("https://a.example", (signInAt(bank.copy(address = false), "jane", "1", " https://a.example ")["fields"] as JsonObject)["address"].toString().trim('"'))
    }

    @Test
    fun `a bank that is here keeps its PIN unless a new one is typed`() {
        assertEquals("""{"again":"Hafenbank","fields":{}}""", signInAgain("Hafenbank", "").toString())
        assertEquals("""{"again":"Hafenbank","fields":{"pin":"1"}}""", signInAgain("Hafenbank", "1").toString())
    }

    @Test
    fun `a sign-in is followed to its end`() = server.with { session ->
        server.answers = { if (it == "POST fints") asks(1, "confirm", "text" to "App", "button" to false) else asks(2, "done", "name" to "Hausbank") }
        at(session).start(NOTHING)
        assertEquals(listOf("Hausbank"), done)
        assertEquals(listOf("""POST fints {"since":26}""", """POST fints/a {"nr":1,"since":26}"""), server.asked)
    }

    @Test
    fun `an answer goes out with the number of its question`() = server.with { session ->
        server.answers = { if (it == "POST fints") asks(1, "tan", "text" to "", "wrong" to false) else asks(2, "tan", "wrong" to true) }
        val bank = at(session)
        bank.start(NOTHING)
        bank.answer("123456")
        assertEquals("""POST fints/a {"nr":1,"answer":"123456","since":26}""", server.asked.last())
        assertEquals(true, bank.question?.wrong)
    }

    @Test
    fun `the bank is asked again after a break in the connection`() = server.with { session ->
        var broken = true
        server.answers = {
            if (it == "POST fints") asks(1, "working")
            else if (broken) server.no("offline", 502).also { broken = false }
            else asks(2, "done", "name" to "Hausbank")
        }
        at(session).start(NOTHING)
        assertEquals(listOf("Hausbank"), done)
        assertEquals(server.asked[1], server.asked[2])
    }

    @Test
    fun `a sign-in that is left before its first answer ends once it is known`() = server.with { session ->
        val first = CompletableDeferred<Unit>()
        server.answers = {
            if (it == "POST fints") {
                runBlocking { first.await() }
                asks(1, "working")
            } else {
                server.said("null")
            }
        }
        val bank = at(session)
        val over = launch { bank.start(NOTHING) }
        until { server.asked.isNotEmpty() }
        bank.stop()
        first.complete(Unit)
        over.join()
        until { server.asked.size == 2 }
        assertEquals("DELETE fints/a", server.asked.last())
        assertNull(bank.question)
        assertEquals(emptyList<String>(), done + failed)
    }

    @Test
    fun `leaving while an answer is under way ends it once`() = server.with { session ->
        val second = CompletableDeferred<Unit>()
        server.answers = {
            when (it) {
                "POST fints" -> asks(1, "tan", "text" to "", "wrong" to false)
                "POST fints/a" -> {
                    runBlocking { second.await() }
                    asks(2, "done", "name" to "Hausbank")
                }
                else -> server.said("null")
            }
        }
        val bank = at(session)
        bank.start(NOTHING)
        val over = launch { bank.answer("123456") }
        until { server.asked.size == 2 }
        bank.stop()
        until { server.asked.size == 3 }
        second.complete(Unit)
        over.join()
        assertEquals(1, server.asked.count { it == "DELETE fints/a" })
        assertEquals(emptyList<String>(), done + failed)
    }

    @Test
    fun `what goes wrong is told and leaves no question behind`() = server.with { session ->
        server.answers = { if (it == "POST fints") asks(1, "working") else server.no("pin_wrong") }
        val bank = at(session)
        bank.start(NOTHING)
        assertEquals(listOf("pin_wrong"), failed)
        assertNull(bank.question)
        bank.stop()
        assertEquals(2, server.asked.size)
    }

    @Test
    fun `the banks of a search say whether their address is known`() {
        val found = WIRE.decodeFromString<FinTsBanks>("""{"product":true,"banks":[{"code":"1","bic":"X","name":"Hafenbank","city":"Kiel","address":false}]}""")
        assertEquals(FinTsBanks(true, listOf(FinTsBank("1", "Hafenbank", "Kiel", address = false))), found)
    }
}
