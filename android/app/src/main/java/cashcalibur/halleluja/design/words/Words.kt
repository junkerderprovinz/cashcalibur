package cashcalibur.halleluja.design.words

import java.text.NumberFormat
import java.util.Locale
import kotlinx.serialization.json.Json

enum class Language(val code: String, val locale: Locale) {
    English("en", Locale.UK),
    German("de", Locale.GERMANY);

    companion object {
        /** The first of the [codes] that the app speaks. */
        fun of(vararg codes: String?): Language = codes.firstNotNullOfOrNull { code -> entries.find { code?.lowercase()?.startsWith(it.code) == true } } ?: English
    }
}

/** The words of the app. The English sentence is the key of its translation, as in the web interface. */
object Words {
    var language = Language.English
        private set

    private var sentences: Map<String, String> = emptyMap()
    private var names: Map<String, String> = emptyMap()
    private var pictures: Map<String, String> = emptyMap()

    /** Loads the tables of [language] with [read], which finds them by their file name. */
    fun speak(language: Language, read: (String) -> String) {
        fun table(name: String) = Json.decodeFromString<Map<String, String>>(read(name))
        this.language = language
        val german = language == Language.German
        sentences = if (german) table("de.json") + table("app-de.json") else emptyMap()
        names = if (german) emptyMap() else table("names.json")
        pictures = if (german) emptyMap() else table("pictures.json")
    }

    internal fun said(message: String) = sentences[message] ?: message.substringBefore('|')
    internal fun name(stored: String) = names[stored] ?: stored
    internal fun picture(stored: String) = pictures[stored] ?: name(stored)
}

private val PLACE = Regex("""\{(\w+)\}""")

/** The wording of an English sentence, with [values] in its places. A part after a bar tells two uses of the same words apart and is never shown. */
fun t(message: String, vararg values: Pair<String, Any?>): String {
    val text = Words.said(message)
    if (values.isEmpty()) return text
    val known = values.toMap()
    return PLACE.replace(text) { (known[it.groupValues[1]] ?: it.value).toString() }
}

/** The parts of a sentence, where every second one is the name of a place. */
fun parts(message: String): List<String> {
    val text = Words.said(message)
    var at = 0
    return buildList {
        for (place in PLACE.findAll(text)) {
            add(text.substring(at, place.range.first))
            add(place.groupValues[1])
            at = place.range.last + 1
        }
        add(text.substring(at))
    }
}

/** Picks the wording for one or for any other number and fills in {n}. */
fun plural(n: Int, one: String, other: String, vararg values: Pair<String, Any?>): String =
    t(if (n == 1) one else other, "n" to NumberFormat.getIntegerInstance(Words.language.locale).format(n), *values)

/** The name of a category, an account or a picture. The ones CashCalibur brings along are stored in German. */
fun named(stored: String): String = Words.name(stored)

/** What a picture or a group of them is called. */
fun pictureName(stored: String): String = Words.picture(stored)

/** What a search can find something by: the name it is stored under and the one on the screen, where that is another. */
fun bothNames(stored: String?): List<String> = if (stored.isNullOrEmpty()) emptyList() else listOf(stored, named(stored)).distinct()

/** Whether a typed name belongs to something that is stored already. */
fun means(typed: String, stored: String): Boolean = bothNames(stored).any { it.equals(typed, ignoreCase = true) }

/** The name to store for what stands in a field: the one it had, unless somebody typed another. */
fun kept(typed: String, was: String?): String = if (was != null && typed == named(was)) was else typed
