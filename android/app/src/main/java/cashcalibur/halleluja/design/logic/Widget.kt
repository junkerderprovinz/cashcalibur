package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.data.Period
import cashcalibur.halleluja.design.data.WidgetPrefs
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import kotlin.math.abs
import kotlinx.serialization.Serializable

/** What the widget says, ready to be shown. */
@Serializable
data class Glance(val label: String, val value: String, val spentLabel: String, val spent: String, val earnedLabel: String, val earned: String)

/** The span the widget counts. Until somebody has turned the wheels, one of their own is the running month. */
val WidgetPrefs.span: Period get() = if (period.kind == "own" && period.from.isEmpty()) period.copy(from = "${Now.month}-01", to = Now.today) else period

fun Books.glance(prefs: WidgetPrefs): Glance {
    val days = daysOf(prefs.span)
    val account = active.find { it.id == prefs.shows }
    val list = data.bookings.filter { it.day in days.from..days.to && (account == null || it.account == account.id) }
    fun show(sum: String) = if (prefs.hide) covered(sum) else sum
    val (label, value) = when {
        account != null -> named(account.name) to worthText(account)
        prefs.shows == "all" -> t("Everything together") to money(worth)
        else -> (if (free.left < 0) freeLabel else t("Left to spend until {day}", "day" to shortDay(payday.day))) to money(abs(free.left))
    }
    return Glance(
        label,
        show(value),
        t("Spending {period}", "period" to days.label),
        show(euros(-total(spending(list)))),
        t("Income {period}", "period" to days.label),
        show(euros(total(list.filter { it.category == INCOME }))),
    )
}
