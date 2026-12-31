package cashcalibur.halleluja.design.logic

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.time.LocalDate

/** What every figure and every date on the screen goes by. */
object Now {
    /** The day the server has, as in 2026-12-31. */
    var today: String by mutableStateOf(LocalDate.now().toString())
    var currency: String by mutableStateOf("EUR")

    /** Whether the figures are covered. */
    var hide: Boolean by mutableStateOf(false)

    val month: String get() = today.take(7)
    val year: String get() = today.take(4)
}
