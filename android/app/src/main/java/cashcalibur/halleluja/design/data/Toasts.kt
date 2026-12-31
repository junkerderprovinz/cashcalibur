package cashcalibur.halleluja.design.data

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** The short word on what has just happened. With [undo] it can be taken back. */
data class Said(val text: String, val undo: String? = null)

class Toasts(private val scope: CoroutineScope) {
    var said: Said? by mutableStateOf(null)
        private set
    private var end: Job? = null

    fun show(text: String, undo: String? = null) {
        said = Said(text, undo)
        end?.cancel()
        // With a button on it that is long enough to get there with a screen reader.
        end = scope.launch {
            delay(if (undo == null) 4000 else 20_000)
            said = null
        }
    }

    fun hide() {
        end?.cancel()
        said = null
    }
}
