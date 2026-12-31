package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Project
import cashcalibur.halleluja.design.data.Rule
import cashcalibur.halleluja.design.words.bothNames
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import kotlinx.serialization.Serializable

/** What a rule looks for and where it puts what it finds. */
@Serializable
data class RuleDraft(val words: List<String>, val place: Place?)

val Rule.place: Place get() = Place(category, sub)

/** The rules whose keywords or category have to do with what somebody [typed]. */
fun Books.rulesAbout(typed: String): List<Rule> = typed.trim().lowercase().let { q ->
    data.rules.filter { q in (it.words + bothNames(it.category) + bothNames(it.sub)).joinToString(" ").lowercase() }
}

/** The collections that gather bookings by their keywords, out of the same search. */
fun Books.gatheringAbout(typed: String): List<Project> = typed.trim().lowercase().let { q ->
    data.projects.filter { it.words.isNotEmpty() && q in "${it.words.joinToString(" ")} ${it.name}".lowercase() }
}

/** The subcategory of a place with its category, or the category alone. */
val Place.full: String get() = if (sub != null && sub != category) "${named(sub)}, ${named(category.orEmpty())}" else label

/** The first of the [words] that a rule other than the one with this [id] looks for. */
fun Books.takenWord(words: List<String>, id: String?): String? = words.find { word -> data.rules.any { r -> r.id != id && r.words.any { it.equals(word, ignoreCase = true) } } }

/** What the keywords of a rule find among the bookings there are. */
fun Books.hitsSaid(words: List<String>, id: String?): String {
    if (words.isEmpty()) return t("The keyword only has to appear somewhere in the name. With four letters or fewer it has to be a word of its own there.")
    val hits = ruleHits(words, id).size
    val said = if (hits == 0) t("No transaction has a name like that so far.") else plural(hits, "Fits 1 transaction.", "Fits {n} transactions.")
    return if (words.size > 1) "${t("One of them in the name is enough.")} $said" else said
}
