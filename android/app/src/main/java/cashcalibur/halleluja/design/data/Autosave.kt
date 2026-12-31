package cashcalibur.halleluja.design.data

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay

private const val PAUSE = 600L

/**
 * A field that saves itself: it shows what is typed at once and sends it after a pause, or when it is left. [save]
 * tells whether the text is kept, and until then the field holds on to it. [run] outlives the window of the field.
 */
class Autosave(private val run: (suspend () -> Unit) -> Job, private val save: suspend (String) -> Boolean) {
    private var typed: String? by mutableStateOf(null)
    private var waiting: String? = null
    private var pause: Job? = null

    fun text(saved: String): String = typed ?: saved

    fun type(text: String) {
        typed = text
        waiting = text
        pause?.cancel()
        pause = run {
            delay(PAUSE)
            // Sends in a job of its own, which the next letter does not cancel.
            flush()
        }
    }

    fun flush() {
        pause?.cancel()
        run { send() }
    }

    private suspend fun send() {
        val text = waiting ?: return
        waiting = null
        val done = save(text)
        if (waiting != null) return
        if (done) typed = null else waiting = text
    }
}
