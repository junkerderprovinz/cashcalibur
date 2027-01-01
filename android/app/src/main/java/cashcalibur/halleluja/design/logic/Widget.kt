package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.data.Period
import cashcalibur.halleluja.design.data.WidgetPrefs
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException

private const val LABEL_WIDTH = 250
private const val PAIR_WIDTH = 340

/** What the widget says, ready to be shown. [brief] is the [label] for a narrow one. */
@Serializable
data class Glance(val label: String, val brief: String, val value: String, val spentLabel: String, val spent: String, val earnedLabel: String, val earned: String)

/** The span the widget counts. Until somebody has turned the wheels, one of their own is the running month. */
val WidgetPrefs.span: Period get() = if (period.kind == "own" && period.from.isEmpty()) period.copy(from = "${Now.month}-01", to = Now.today) else period

/** What the widget said last. Figures that another version of the app wrote down differently are gone until the server answers. */
fun glanceOf(kept: String): Glance? = try {
    WIRE.decodeFromString<Glance>(kept)
} catch (_: SerializationException) {
    null
}

/** The same with the labels a widget of this [width] in dp has room for. */
fun Glance.fitted(width: Int): Glance = copy(
    label = if (width < LABEL_WIDTH) brief else label,
    spentLabel = if (width < PAIR_WIDTH) t("Spending") else spentLabel,
    earnedLabel = if (width < PAIR_WIDTH) t("Income|all of it") else earnedLabel,
)

fun Books.glance(prefs: WidgetPrefs): Glance {
    val days = daysOf(prefs.span)
    val account = active.find { it.id == prefs.shows }
    val list = data.bookings.filter { it.day in days.from..days.to && (account == null || it.account == account.id) }
    fun show(sum: String) = if (prefs.hide) covered(sum) else sum
    val (label, brief, value) = when {
        account != null -> named(account.name).let { Triple(it, it, worthText(account)) }
        prefs.shows == "all" -> Triple(t("Everything together"), t("Everything"), money(worth))
        free.left < 0 -> Triple(freeLabel, t("Short by"), money(-free.left))
        else -> Triple(t("Left to spend until {day}", "day" to shortDay(payday.day)), t("Left to spend|until payday"), money(free.left))
    }
    return Glance(
        label,
        brief,
        show(value),
        t("Spending {period}", "period" to days.label),
        show(euros(-total(spending(list)))),
        t("Income {period}", "period" to days.label),
        show(euros(total(list.filter { it.category == INCOME }))),
    )
}
