package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.words.t

/** The time a list of bookings can be cut to. [One] is a month of the person's own choice, [Own] any days. */
enum class Stretch(val reach: Reach? = null) { All, Month, Three(Reach.Three), Six(Reach.Six), Year(Reach.Year), One, Own(Reach.Own) }

val Stretch.label: String
    get() = when (this) {
        Stretch.All -> t("All")
        Stretch.Month -> t("This month")
        Stretch.Three -> t("Last 3 months")
        Stretch.Six -> t("Last 6 months")
        Stretch.Year -> t("This year")
        Stretch.One -> t("One month")
        Stretch.Own -> t("Your own period")
    }

/** Which choice of time a filter stands for. */
fun stretchOf(f: Filter): Stretch = when {
    f.month != null -> if (f.month == Now.month) Stretch.Month else Stretch.One
    f.range != null -> Stretch.entries.find { it.reach == f.range.reach } ?: Stretch.Own
    else -> Stretch.All
}

/** The filter with another choice of time. A stretch of one's own starts with the days that are shown. */
fun Books.stretched(f: Filter, to: Stretch): Filter = when (to) {
    Stretch.All -> f.copy(month = null, range = null)
    Stretch.Month -> f.copy(month = Now.month, range = null)
    Stretch.One -> f.copy(month = f.month ?: Now.month, range = null)
    Stretch.Own -> f.copy(month = null, range = (f.range ?: monthRange(f.month ?: Now.month)).copy(reach = Reach.Own))
    Stretch.Year -> f.copy(month = null, range = thisYear())
    Stretch.Three, Stretch.Six -> f.copy(month = null, range = last(to.reach!!))
}
