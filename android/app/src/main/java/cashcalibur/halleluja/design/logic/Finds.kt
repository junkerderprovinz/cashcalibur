package cashcalibur.halleluja.design.logic

private const val FOUND = 5

/** Counts how often somebody presses [choice] while it is chosen already. The fifth time in a row finds what is hidden behind it. */
class Taps<T>(private val choice: T) {
    private var count = 0

    fun press(pressed: T, before: T): Boolean {
        count = if (pressed == choice && before == choice) count + 1 else 0
        if (count < FOUND) return false
        count = 0
        return true
    }
}

/** Finds the disco in cards that are made colourful five times, each soon after the last. Times are in milliseconds. */
class Flips {
    private var count = 0
    private var last = 0L

    fun turnOn(now: Long): Boolean {
        count = if (count > 0 && now - last <= SOON) count + 1 else 1
        last = now
        if (count < FOUND) return false
        count = 0
        return true
    }

    private companion object {
        const val SOON = 3000L
    }
}
