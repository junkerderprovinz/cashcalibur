package cashcalibur.halleluja.design.data

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/** Decides when the app covers itself and asks for the screen lock of the phone: at a cold start and after more than a minute away. */
class AppLock {
    var locked by mutableStateOf(false)
        private set

    /** How often the phone has turned somebody away. */
    var refusals by mutableIntStateOf(0)
        private set
    private var cold = true
    private var leftAt: Long? = null

    /** The app came to the front at [now]. A phone without a screen lock has nothing to ask for. */
    fun entered(enabled: Boolean, secure: Boolean, now: Long) {
        val away = leftAt
        locked = enabled && secure && (locked || cold || away != null && now - away > MINUTE)
        cold = false
        leftAt = null
    }

    fun left(now: Long) {
        leftAt = now
    }

    fun unlocked() {
        locked = false
    }

    fun refused() {
        refusals++
    }

    private companion object {
        const val MINUTE = 60_000L
    }
}
