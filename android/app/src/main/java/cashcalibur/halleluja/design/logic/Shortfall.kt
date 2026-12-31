package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.words.t
import kotlin.math.abs
import kotlin.math.roundToLong

/** What stands above the free amount. A shortfall is shown as the positive sum that is missing. */
val Books.freeLabel: String get() = t(if (free.left < 0) "Until {day} you're short by" else "You can still spend this until {day}", "day" to shortDay(payday.day))

val Books.freeLine: String
    get() {
        val then = if (paid) t("Then your salary comes in.") else t("Then the month is over.")
        return if (free.left < 0) then else "$then ${t("Until then that is {sum} a day.", "sum" to euros(free.perDay))}"
    }

/** The same for what is left on a day ahead, or on the last one where none is given. */
fun Books.leftLabel(left: Long, day: String? = null): String {
    val short = left < 0
    return when {
        day != null -> t(if (short) "On {day} you'll be short by about" else "On {day} you'll still have about", "day" to shortDay(day))
        paid -> if (short) t("On payday you'll be short by about") else t("On payday you'll still have about")
        else -> if (short) t("At the end of the month you'll be short by about") else t("At the end of the month you'll still have about")
    }
}

/** How it ends if spending goes on like this, as the second half of a sentence. */
val Books.outlook: String
    get() {
        val left = (free.atPayday / 100.0).roundToLong() * 100
        val sum = "sum" to euros(abs(left))
        return when {
            left < 0 && paid -> t("you'll be short by about {sum} on payday", sum)
            left < 0 -> t("you'll be short by about {sum} at the end of the month", sum)
            paid -> t("you'll still have about {sum} on payday", sum)
            else -> t("you'll still have about {sum} at the end of the month", sum)
        }
    }
