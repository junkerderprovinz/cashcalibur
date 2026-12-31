package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.words.t
import kotlin.math.roundToInt

/** How many months lie between two debits, as a choice says it and as it follows an amount. */
class Rhythm(val every: Int, val label: String, val per: String)

val rhythms: List<Rhythm>
    get() = listOf(
        Rhythm(1, t("Every month"), t("a month")),
        Rhythm(2, t("Every 2 months"), t("every 2 months")),
        Rhythm(3, t("Every quarter"), t("a quarter")),
        Rhythm(6, t("Every 6 months"), t("every 6 months")),
        Rhythm(12, t("Every year"), t("a year")),
        Rhythm(24, t("Every 2 years"), t("every 2 years")),
    )

/** Any other number of months reads like those to pick from. */
fun rhythmFor(every: Int): Rhythm = rhythms.find { it.every == every } ?: run {
    val said = if (every % 12 != 0) t("every {n} months", "n" to every) else t("every {n} years", "n" to every / 12)
    Rhythm(every, said.replaceFirstChar(Char::uppercase), said)
}

val Contract.rhythm: Rhythm get() = rhythmFor(every ?: 1)

/** The rhythm that fits the distance between the last debits, newest first, once there are two. Those less than half a month apart belong together. */
fun foundRhythm(days: List<String>): Rhythm? {
    val before = days.find { daysBetween(it, days[0]) > 15 } ?: return null
    return rhythms.find { it.every == (daysBetween(before, days[0]) / 30.44).roundToInt() }
}

/** Whether a contract has taken its last debit. */
val Contract.over: Boolean get() = if (until != null) until < Now.month else next == null

/** A debit that has not come by today is expected tomorrow. Nothing once a contract has taken its last one. */
val Contract.nextDebit: String? get() = next?.let { if (it > Now.today) it else nextDayOf(Now.today) }
