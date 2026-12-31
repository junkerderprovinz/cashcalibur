package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.data.Sub
import cashcalibur.halleluja.design.words.pictureName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonPrimitive

/** A category everybody can start with, and its subcategories with their pictures. */
@Serializable
data class Entry(val name: String, val art: String, val hue: Int, val subs: List<List<String>> = emptyList(), val kind: Kind? = null, val ask: String? = null) {
    val category: Category get() = Category(name = name, art = art, hue = JsonPrimitive(hue), kind = kind, subs = subs.map { (name, art) -> Sub(name, art) })
}

/** What the web interface keeps in its tables: the categories to start with, and all pictures with their names and the words they are found by. */
@Serializable
private class Tables(val base: List<Entry>, val optional: List<Entry>, val unspent: List<Entry>, val pictures: List<List<String>>, val reserve: List<JsonArray>)

data class Drawing(val art: String, val name: String, val words: String)

class Catalog(text: String) {
    private val tables = Json.decodeFromString<Tables>(text)
    val base: List<Entry> get() = tables.base
    val optional: List<Entry> get() = tables.optional
    val unspent: List<Entry> get() = tables.unspent
    val pictures: List<Drawing> = tables.pictures.map(::drawing)

    /** More pictures in groups. */
    val reserve: List<Pair<String, List<Drawing>>> = tables.reserve.map { (group, list) -> group.jsonPrimitive.content to Json.decodeFromJsonElement<List<List<String>>>(list).map(::drawing) }

    private val groups = reserve.flatMap { (group, list) -> list.map { it.art to group } }.toMap()
    private val spare = reserve.flatMap { it.second }

    /** The group a picture beyond the usual ones is in. */
    fun groupOf(art: String?): String? = groups[art]

    /** The [usual] pictures and all others that have to do with what somebody [typed]. */
    fun find(typed: String, usual: List<Drawing> = pictures): List<Drawing> = plain(typed.trim()).let { q ->
        (usual + spare).filter { q in plain("${it.name} ${pictureName(it.name)} ${it.words}") }
    }

    private val usually = pictures.map { it.art to plain(it.words).split(' ').filter(String::isNotEmpty) }
    private val seldom = spare.map { it.art to plain("${it.name} ${it.words}").split(BREAKS).filter(String::isNotEmpty) }

    /** The picture that fits a name best, if any does. */
    fun guess(name: String): String? {
        val typed = plain(name).split(BREAKS).filter { it.length > 2 }
        fun among(list: List<Pair<String, List<String>>>, fits: (word: String, typed: String) -> Boolean) =
            list.find { (_, words) -> words.any { word -> typed.any { fits(word, it) } } }?.first
        return among(usually) { word, it -> it.startsWith(word) || (it.length > 3 && word.startsWith(it)) }
            ?: among(seldom) { word, it -> word == it }
            ?: among(seldom) { word, it -> it.length > 4 && word.startsWith(it) }
    }

    private val known = (pictures + reserve.flatMap { it.second }).map { it.art to wordsIn(it.name) }
    private val countries = known.filter { (art) -> art.startsWith("i-") }

    /** The picture whose whole name stands in the text. */
    private fun namedIn(text: String, among: List<Pair<String, Set<String>>>): String? = wordsIn(text).let { all -> among.find { (_, words) -> all.containsAll(words) }?.first }

    /** The picture of what was bought: the person's own, then a country or a thing the booking names, then that of its journey. Without one its category speaks for it. */
    fun pictureOf(b: Booking, books: Books): String? {
        if (b.art != null || b.route != null || b.fix) return b.art
        val note = books.noteOf(b).text
        val ki = books.data.ki
        return namedIn("${b.name} $note ${b.purpose.orEmpty()}", countries)
            ?: namedIn(note, known)
            ?: b.hintArt.takeIf { ki.on && ki.notes && b.note == null }
            ?: books.data.projects.find { it.id == b.project }?.art?.takeIf { b.category == "Freizeit & Reisen" && it.startsWith("i-") }
    }

    /** What somebody starts with who picked these on the way in. */
    fun firstWith(picked: Set<String>): List<Category> =
        (base.dropLast(1) + optional.filter { it.name in picked } + base.takeLast(1) + unspent).map { it.category }

    private companion object {
        val BREAKS = Regex("""[^\p{L}]+""")
        fun wordsIn(s: String): Set<String> = s.lowercase().split(BREAKS).filterTo(HashSet()) { it.isNotEmpty() }
        fun drawing(parts: List<String>) = Drawing(parts[0], parts[1], parts.getOrElse(2) { "" })
    }
}

private val PLAIN = Regex("[a-z0-9-]+")

/** Where a picture lies on the server. A name can come from somebody else, so nothing but a plain one gets into the address. */
fun pathOf(art: String?): String? = if (art != null && PLAIN.matches(art)) "kat/weich-$art.webp" else null
