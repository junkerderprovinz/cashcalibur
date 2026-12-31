package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Hit
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.words.kept
import cashcalibur.halleluja.design.words.means
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonObject

/** A category as it is saved. */
@Serializable
data class CategoryDraft(val id: String?, val name: String, val limit: Long?, val tax: Boolean, val art: String?, val hue: JsonPrimitive, val subs: List<SubDraft>, val kind: Kind?, val words: String)

/** [was] is the name the subcategory is stored under so far. */
@Serializable
data class SubDraft(val name: String, val art: String?, val tax: Boolean, val was: String?)

fun draftOf(c: Category) = CategoryDraft(c.id, c.name, c.limit, c.tax == true, c.art, c.hue, c.subs.map { SubDraft(it.name, it.art, it.tax == true, it.name) }, c.kind, c.words)

/** A subcategory while somebody edits it. One that is [guessed] takes the picture that fits its name. */
@Serializable
data class SubPart(val key: Int, val was: String? = null, val name: String = "", val art: String? = null, val guessed: Boolean = false, val tax: Boolean = false)

fun partsOf(c: Category): List<SubPart> = c.subs.mapIndexed { i, s -> SubPart(i, s.name, named(s.name), s.art, tax = s.tax == true) }

/** Those that have a name. */
val List<SubPart>.filled: List<SubPart> get() = map { it.copy(name = it.name.trim()) }.filter { it.name.isNotEmpty() }

/** Whether two of them have one name, be it the stored one or the one that is shown. */
val List<SubPart>.hasTwins: Boolean
    get() = withIndex().any { (i, s) -> indexOfFirst { it.name.equals(s.name, ignoreCase = true) || means(s.name, kept(it.name, it.was)) } != i }

/** Whether another category than [but] is called what somebody [typed]. */
fun Books.isTaken(typed: String, but: String?): Boolean = typed.isNotBlank() && (data.categories.filter { it.id == null || it.id != but }.map { it.name } + NO_CATEGORY).any { means(typed.trim(), it) }

/** What of a category goes on the tax return. */
fun taxSaid(all: Boolean, parts: List<SubPart>): String {
    val some = parts.filter { it.tax }.map { it.name }
    return if (all) t("Everything") else if (some.isEmpty()) t("None of it") else t("Only {name}", "name" to joined(some))
}

/** How many bookings a deleted category had, and how many of them have none since. */
@Serializable
data class Gone(val all: Int, val open: Int)

/** What to say once a category is deleted and its bookings went [to] a place. With [anew] the assistant has sorted them. */
fun goneSaid(category: String, gone: Gone, to: Place?, anew: Boolean): String {
    val name = "name" to named(category)
    return when {
        gone.all == 0 -> t("{name} has been deleted.", name)
        anew && gone.open > 0 -> plural(gone.open, "{name} has been deleted. 1 transaction is left without a category.", "{name} has been deleted. {n} transactions are left without a category.", name)
        anew -> plural(gone.all, "{name} has been deleted and 1 transaction sorted again.", "{name} has been deleted and {n} transactions sorted again.", name)
        to == null -> plural(gone.all, "{name} has been deleted. 1 transaction now has no category.", "{name} has been deleted. {n} transactions now have no category.", name)
        else -> plural(gone.all, "{name} has been deleted. 1 transaction is now in {place}.", "{name} has been deleted. {n} transactions are now in {place}.", name, "place" to to.label)
    }
}

/** The server writes the place of a [Hit] beside its other fields. */
@Serializable
private data class FlatHit(val name: String, val category: String? = null, val sub: String? = null, val count: Int = 0, val from: String? = null)

/** What the assistant would put into a category, out of its answer. */
fun hitsIn(answer: JsonElement): List<Hit> =
    WIRE.decodeFromJsonElement<List<FlatHit>>(answer.jsonObject.getValue("hits")).map { Hit(it.name, Place(it.category, it.sub), it.count, it.from) }

fun sortIn(hits: List<Hit>): JsonObject = command("sortIn", "hits" to hits.map { WIRE.encodeToJsonElement(FlatHit(it.name, it.place.category, it.place.sub, it.count, it.from)) })

/** Where these bookings are so far and where they would go. */
fun fittingSaid(h: Hit): String {
    val values = arrayOf("transactions" to count(h.count), "category" to named(h.from.orEmpty()), "sub" to named(h.place.sub.orEmpty()))
    if (h.place.sub != null) return t(if (h.from != null) "{transactions}, so far in {category}, then in {sub}" else "{transactions}, so far without a category, then in {sub}", *values)
    return t(if (h.from != null) "{transactions}, so far in {category}" else "{transactions}, so far without a category", *values)
}

/** A category while somebody edits it. Without a picture of its own it is [guessed] and takes the one that fits its name, and [was] is what it is stored under so far. */
@Serializable
data class CategoryForm(
    val name: String,
    val art: String?,
    val guessed: Boolean,
    val hue: JsonPrimitive,
    val limit: String,
    val words: String,
    val subs: List<SubPart>,
    val tax: Boolean,
    val was: String?,
) {
    /** Goes on with the parts alone: without one of them the whole becomes the others. */
    fun gathering(key: Int, on: Boolean) = copy(tax = false, subs = subs.map { if (it.key == key) it.copy(tax = on) else if (tax) it.copy(tax = true) else it })

    fun changed(key: Int, change: (SubPart) -> SubPart) = copy(subs = subs.map { if (it.key == key) change(it) else it })
}

/** The form of a category that is there, or of a new one, whose colour is the next in the palette. */
fun Books.formOf(c: Category?): CategoryForm =
    if (c == null) CategoryForm("", null, guessed = true, JsonPrimitive(data.categories.size % COLOURS), "", "", emptyList(), tax = false, was = null)
    else CategoryForm(named(c.name), c.art, guessed = false, c.hue, c.limit?.let(::asTyped).orEmpty(), c.words, partsOf(c), c.tax == true, c.name)

private const val COLOURS = 8

fun Catalog.artOf(f: CategoryForm): String? = if (f.guessed) guess(f.name) else f.art

fun Catalog.artOf(s: SubPart): String? = if (s.guessed) guess(s.name) else s.art

/** What the form comes to once it is saved. */
fun Catalog.draftOf(f: CategoryForm) = CategoryDraft(
    id = null,
    name = kept(f.name.trim(), f.was),
    limit = toCents(f.limit)?.takeIf { it > 0 },
    tax = f.tax,
    art = artOf(f),
    hue = f.hue,
    subs = f.subs.filled.map { SubDraft(kept(it.name, it.was), artOf(it), it.tax, it.was) },
    kind = null,
    words = f.words.trim(),
)
