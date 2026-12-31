package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Goal
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.words.t
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.roundToLong
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.encodeToJsonElement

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

/** Whether the person can have others save for a goal. One that nobody shares yet has to lie on an account of their own. */
fun Books.canShare(g: Goal): Boolean = isOwner(g) && (g.joint != null || account(g.account)?.let(::isMine) == true)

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

/** The name under which the server remembers that somebody has seen the idea. */
const val SAVING_IDEA = "sparen"

private const val MOST_MORE = 8000L
private const val LEAST_MORE = 1000L

/** What the assistant would put aside on top: [more] a month for a [goal], of the [over] that an ordinary month leaves, to reach it by [end]. */
class SavingIdea(val goal: Goal, val more: Long, val over: Long, val end: String)

/** Half of what is left over, in tens, for the goal that is closest. There is none once it is among what was [seen]. */
fun Books.savingIdea(seen: List<String>): SavingIdea? {
    if (!data.ki.on || !data.ki.saving || SAVING_IDEA in seen || finished.isEmpty()) return null
    val over = finished.sumOf { flowOf(monthRange(it)).left }.toDouble() / finished.size
    val more = minOf(MOST_MORE, floor(over / 2000).toLong() * 1000)
    if (more < LEAST_MORE) return null
    val goal = data.goals.filter { it.joint == null && !it.done && arriving(it) > 0 }.minByOrNull { it.target - it.saved } ?: return null
    val monthly = arriving(goal)
    val end = goalEnd(goal.copy(monthly = monthly + more))
    return if (end == null || end == goalEnd(goal.copy(monthly = monthly))) null else SavingIdea(goal, more, over.roundToLong(), end)
}

/** The command that keeps a goal, where one without an id is new. Those in [shared] save for a new one too. */
fun putGoal(g: Goal, shared: List<String> = emptyList()): JsonObject = command(
    "putGoal",
    "goal" to mapOf(
        "id" to g.id.ifEmpty { null },
        "name" to g.name,
        "art" to g.art,
        "target" to g.target,
        "saved" to g.saved,
        "monthly" to g.monthly,
        "account" to g.account,
        "feeds" to WIRE.encodeToJsonElement(g.feeds),
        "shared" to shared,
    ),
)

/** The account a new goal starts on: the best one to save on, or else the first. */
fun Books.usualHolder(): String? = holders().let { list -> (list.find { it.kind == "sparen" && it.everyday != null } ?: list.firstOrNull())?.id }

/** What can still be put into a goal on this account, or taken out of it. Nothing sets a limit where its account is not known. */
fun Books.mostFor(g: Goal, account: String?, into: Boolean): Long? = if (!into) g.saved else account?.let { maxOf(0, unplanned(it)) }

/** The command that moves money into a goal, or out of it with an [amount] below zero, onto the [account] that was chosen for it just now. */
fun payIn(g: Goal, account: String?, amount: Long): JsonObject {
    val pay = command("payIn", "id" to g.id, "amount" to amount)
    return if (account == g.account) pay else command("all", "commands" to listOf(putGoal(g.copy(account = account)), pay))
}
