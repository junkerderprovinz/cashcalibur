package cashcalibur.halleluja.design.data

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class AutosaveTest {
    private val sent = mutableListOf<String>()
    private var kept = true

    private fun TestScope.field(save: suspend (String) -> Boolean = { sent += it; kept }) = Autosave({ launch { it() } }, save)

    @Test
    fun `it sends after a pause and only the last text`() = runTest {
        val field = field()
        field.type("a")
        advanceTimeBy(400)
        field.type("ab")
        advanceTimeBy(400)
        assertEquals(emptyList<String>(), sent)
        advanceTimeBy(201)
        runCurrent()
        assertEquals(listOf("ab"), sent)
        assertEquals("saved", field.text("saved"))
    }

    @Test
    fun `leaving the field sends at once and only once`() = runTest {
        val field = field()
        field.type("a")
        field.flush()
        advanceTimeBy(1000)
        assertEquals(listOf("a"), sent)
    }

    @Test
    fun `a refused text stays in the field and goes out with the next try`() = runTest {
        kept = false
        val field = field()
        field.type("a")
        field.flush()
        runCurrent()
        assertEquals("a", field.text("saved"))
        kept = true
        field.flush()
        runCurrent()
        assertEquals(listOf("a", "a"), sent)
        assertEquals("saved", field.text("saved"))
    }

    @Test
    fun `what is typed while the last text is under way stays`() = runTest {
        val answer = CompletableDeferred<Boolean>()
        val field = field { sent += it; if (sent.size == 1) answer.await() else true }
        field.type("a")
        field.flush()
        runCurrent()
        field.type("ab")
        answer.complete(true)
        runCurrent()
        assertEquals("ab", field.text("saved"))
        advanceTimeBy(601)
        runCurrent()
        assertEquals(listOf("a", "ab"), sent)
    }
}
