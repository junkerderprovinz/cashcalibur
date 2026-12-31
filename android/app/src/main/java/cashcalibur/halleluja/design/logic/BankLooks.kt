package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** The tile of a brand and the ink on it. One that is [lit] has a drawing of its own for that, and one of a [word] is as wide as its name. */
@Serializable
data class Brand(val tile: String, val ink: String, val lit: Boolean = false, val word: Boolean = false)

/** The colours and the [mark] a bank is known by, both by the names in [BankLooks.brands]. [word] is its name as the bank writes it. */
@Serializable
data class BankLook(val ground: String, val ink: String, val text: String = ink, val mark: String? = null, val word: String? = null)

@Serializable
data class Exchange(val id: String, val name: String)

@Serializable
private class LookTables(
    val marks: Map<String, Brand>,
    val banks: Map<String, BankLook>,
    val names: List<List<String>>,
    val grounds: List<List<String>>,
    val arts: List<List<String>>,
    val exchanges: List<Exchange>,
)

/** What stands large and faint behind an account: a mark, a picture, or neither for the sign of any bank. */
data class Backdrop(val mark: String? = null, val art: String? = null)

/** A second login at the same bank gets a number behind the name. */
fun plainName(bank: String): String = bank.replace(NUMBERED, "")

private val NUMBERED = Regex(""" \d+$""")
private val BREAKS = Regex("""[^\p{L}]+""")
private val WORD = Regex("""(?<!\S)\S""")
private val OTHER = BankLook("#2F4A63", "#FFFFFF")

/** How banks and accounts look, from the tables of the web interface. */
class BankLooks(text: String, catalog: Catalog) {
    private val tables = Json.decodeFromString<LookTables>(text)
    val brands: Map<String, Brand> get() = tables.marks
    val exchanges: List<Exchange> get() = tables.exchanges
    private val names = tables.names.map { (shape, name) -> Regex(shape, RegexOption.IGNORE_CASE) to name }
    private val under = buildMap { for ((ground, ink, arts) in tables.grounds) arts.split(" ").forEach { put(it, BankLook(ground, ink)) } }
    private val arts = tables.arts.map { (art, words) -> art to words.split(" ") }

    /** All pictures, those that suit an account first. */
    val pictures: List<Drawing> = (catalog.reserve.flatMap { it.second } + catalog.pictures).associateByTo(HashMap()) { it.art }.let { every ->
        val first = tables.arts.map { (art, words) -> every.getValue(art).let { it.copy(words = "${it.words} $words") } }
        first + catalog.pictures.filter { p -> first.none { it.art == p.art } }
    }

    private fun known(name: String): String? = names.find { (shape) -> shape.containsMatchIn(name) }?.second

    /** Any name but the bank's own is written out, since the lettering of the bank leaves the rest away. */
    fun lookOf(bank: String): BankLook = tables.banks[bank]
        ?: (tables.banks[plainName(bank)] ?: tables.banks[known(bank)])?.copy(word = null)
        ?: OTHER

    /** The picture a name makes plain. */
    fun guess(name: String): String? {
        val words = name.lowercase().split(BREAKS).filter { it.length > 2 }
        return arts.find { (_, all) -> all.any { a -> words.any { w -> w == a || (w.length > 4 && a.startsWith(w)) || (a.length > 4 && w.startsWith(a)) } } }?.first
    }

    fun artOf(a: Account): String = a.art ?: sorted(a)

    private fun sorted(a: Account): String = if (a.kind == CRYPTO) PURSE else a.said.art

    /** The brand a name bears as a word of its own, at its start or behind others as in "Mein PayPal". */
    private fun brandIn(name: String): String? = WORD.findAll(name).firstNotNullOfOrNull { at ->
        val rest = name.substring(at.range.first)
        known(rest) ?: tables.exchanges.find { startsWith(rest, it.name) }?.name
    }

    private fun startsWith(text: String, name: String) = text.startsWith(name, ignoreCase = true) && text.getOrNull(name.length)?.isLetter() != true

    /** Whether the picture is one the name or the sort brought along, so that nobody chose it. */
    private fun isGuessed(a: Account) = a.art == null || a.art in listOf(guess(a.name), Sort.guess(a.name)?.art, sorted(a))

    private fun brandLook(a: Account): BankLook? {
        val brand = (if (isGuessed(a)) brandIn(a.name) else null)?.ifEmpty { null } ?: return null
        val look = tables.banks.getValue(brand)
        return if (a.name == brand) look else look.copy(word = null)
    }

    /** The colours and the mark of an account: those of its bank, of the brand it is named after, or what suits its picture. */
    fun lookOf(a: Account): BankLook = if (a.bank != null) lookOf(a.bank) else brandLook(a) ?: under[artOf(a)] ?: OTHER

    /** Whether an account shows a picture of ours instead of a mark. */
    fun isPictured(a: Account): Boolean = a.bank == null && lookOf(a).mark == null

    fun backdropOf(a: Account): Backdrop = lookOf(a).mark?.let { Backdrop(mark = it) } ?: if (a.bank == null) Backdrop(art = artOf(a)) else Backdrop()

    private companion object {
        const val PURSE = "boerse"
    }
}
