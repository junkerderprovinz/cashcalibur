package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Goal
import cashcalibur.halleluja.design.words.t
import kotlin.math.ceil

/** Everything that is in a goal, whoever has put it there. */
val Goal.inside: Long get() = joint?.people?.sumOf { it.saved } ?: saved

/** What a goal comes to for the person: all of it that the others have not saved yet. */
val Goal.ownTarget: Long get() = maxOf(saved, target - inside + saved)
val Goal.done: Boolean get() = inside >= target

/** What lies on an account and is not meant for a goal yet. */
fun Books.unplanned(account: String): Long {
    val a = account(account)
    return (a?.balance ?: 0) - (a?.meant ?: 0) - data.goals.filter { it.account == account }.sumOf { it.saved }
}

/** Those who save for a goal beside the person. */
fun Books.savers(g: Goal): List<String> = g.joint?.people.orEmpty().map { it.person }.filter { it != data.person.id }

/** Whether the person decides what the goal is and who is in it. */
fun Books.isOwner(g: Goal): Boolean = g.joint == null || g.joint.owner == data.person.id

/** The month a goal is reached in, unless that is more than a hundred years away. */
fun goalEnd(g: Goal): String? {
    if (g.monthly <= 0) return null
    val months = ceil((g.target - g.saved).toDouble() / g.monthly)
    return if (months <= CENTURY) monthAfter(Now.month, months.toInt()) else null
}

/** Tells a single time that something has been reached which was still open at the start. */
fun onceReached(reached: () -> Boolean): () -> Boolean {
    var waiting = !reached()
    return { (waiting && reached()).also { if (it) waiting = false } }
}

private fun together(n: Int) = when (n) {
    2 -> t("Two of you")
    3 -> t("Three of you")
    4 -> t("Four of you")
    5 -> t("Five of you")
    6 -> t("Six of you")
    else -> t("{n} of you", "n" to n)
}

/** How far a goal is, for the line below its name. */
fun Books.goalLine(g: Goal): String {
    if (g.joint != null) {
        val state = if (g.done) t("reached") else g.joint.end?.let { t("done in {month}", "month" to farMonth(it)) } ?: t("still open")
        return "${together(g.joint.people.size)}, $state"
    }
    val monthly = arriving(g)
    val end = goalEnd(g.copy(monthly = monthly))
    return when {
        g.done -> t("reached")
        end != null -> t("done in {month}", "month" to farMonth(end))
        monthly > 0 -> t("done in over 100 years")
        g.monthly > 0 -> t("nothing is being added at the moment")
        else -> t("no fixed amount a month")
    }
}
