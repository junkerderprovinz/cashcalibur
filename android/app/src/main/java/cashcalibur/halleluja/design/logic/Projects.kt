package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Project
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

fun Books.collected(project: String): List<Booking> = data.bookings.filter { it.project == project }

private fun Books.spentOf(list: List<Booking>): Long = -total(spending(list))

/** What everything in a collection has cost, whatever its category. */
fun Books.costOf(project: String): Long = spentOf(collected(project))

/** The same by category, the most first. */
fun Books.costsOf(project: String): List<Part> {
    val byCategory = collected(project).groupBy { it.category }
    return data.categories.map { Part(it.name, spentOf(byCategory[it.name].orEmpty())) }.filter { it.sum > 0 }.sortedByDescending { it.sum }
}

val Project.isOn: Boolean get() = Now.today in from..to

/** The collections, the latest first. */
val Books.newestProjects: List<Project> get() = data.projects.sortedByDescending { it.from }

/** Whether the words of a collection take a booking in, which the server then does. */
fun Books.gathers(p: Project, b: Booking): Boolean =
    b.amount < 0 && !b.aside && b.contract == null && b.route == null && !b.fix && b.day <= p.to && (p.early || b.day >= p.from) &&
        "${b.name} ${b.category.orEmpty()} ${b.sub.orEmpty()} ${noteOf(b).text} ${b.purpose.orEmpty()}".lowercase().let { said -> p.words.any { it.lowercase() in said } }

private const val NEAR = 3

/** What can go into a collection: everything a search finds, or without one what was paid around its days and is in no other. */
fun Books.offeredFor(p: Project, find: String): List<Booking> {
    val word = find.trim().lowercase()
    if (word.isNotEmpty()) return data.bookings.filter { word in "${nameOf(it)} ${named(it.sub.orEmpty())} ${named(it.category.orEmpty())} ${noteOf(it).text}".lowercase() }
    val near = nextDayOf(p.from, -NEAR)..nextDayOf(p.to, NEAR)
    return data.bookings.filter { it.project == p.id || (it.day in near && it.amount < 0 && !it.aside && it.contract == null && it.project.isNullOrEmpty()) }
}

/** What is said below the cost of a collection. */
fun Books.projectLine(p: Project): String {
    val cost = costOf(p.id)
    val days = daysBetween(p.from, minOf(p.to, data.today)) + 1
    return when {
        p.budget != null && cost > p.budget -> t("{sum} more than planned", "sum" to euros(cost - p.budget))
        p.budget != null -> t("{sum} left of {budget}", "sum" to euros(p.budget - cost), "budget" to exact(p.budget))
        collected(p.id).isNotEmpty() && days > 0 -> t("{sum} a day", "sum" to euros(cost / days))
        else -> t("No transactions in it yet")
    }
}

/** A collection as the server takes it. A new one has no id yet. */
val Project.sent: JsonObject
    get() = buildJsonObject {
        put("name", name)
        put("art", art)
        put("from", from)
        put("to", to)
        put("budget", budget)
        put("words", jsonOf(words))
        put("early", early)
        put("id", id.ifEmpty { null })
    }
