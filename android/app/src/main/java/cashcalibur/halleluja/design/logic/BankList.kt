package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.words.Words
import cashcalibur.halleluja.design.words.t
import java.text.Collator
import java.util.Locale
import kotlinx.serialization.Serializable

/** A bank as Enable Banking lists it. [connected] is the name of the bank here that is connected to it. */
@Serializable
data class Listed(val name: String, val country: String, val personal: Boolean = false, val business: Boolean = false, val connected: String? = null)

/** Banks that hand out less than the rest. The [byFile] ones have no way in at all, so their export is read instead. */
enum class BankLimit(val bank: String, val byFile: Boolean = false) {
    TradeRepublic("Trade Republic"),
    ScalableCapital("Scalable Capital", byFile = true);

    val short: String
        get() = when (this) {
            TradeRepublic -> t("only amounts and dates")
            ScalableCapital -> t("only with a CSV export")
        }

    val text: String?
        get() = when (this) {
            TradeRepublic -> t("Trade Republic only shares amounts and dates this way. Names and investments are added when you import the CSV export from their app.")
            ScalableCapital -> null
        }

    companion object {
        fun of(bank: String): BankLimit? = entries.find { it.bank == bank }
    }
}

private val GAP = Regex("""\s+""")

private fun fits(name: String, find: String) = find.lowercase().split(GAP).all { it in name.lowercase() }

/** The banks that can only be read from a file, as far as the search means them. */
fun fileOnly(find: String): List<BankLimit> = BankLimit.entries.filter { it.byFile && fits(it.bank, find) }

/** The bank whose name was typed comes first, then those of the [home] country, then whatever begins with what was typed. */
fun findBanks(list: List<Listed>, find: String, home: String, country: String? = null): List<Listed> {
    val start = find.trim().lowercase()
    val byName = Collator.getInstance(Words.language.locale)
    return list.filter { (country == null || it.country == country) && fits(it.name, find) && BankLimit.of(it.name)?.byFile != true }
        .sortedWith(compareBy<Listed>({ it.name.lowercase() != start }, { it.country != home }, { !it.name.lowercase().startsWith(start) }).thenComparing({ it.name }, byName))
}

fun countryName(code: String): String = Locale("", code).getDisplayCountry(Words.language.locale)

/** The countries of the banks, each with its name. */
fun countriesIn(list: List<Listed>): List<Pair<String, String>> =
    list.map { it.country }.distinct().map { it to countryName(it) }.sortedWith(compareBy(Collator.getInstance(Words.language.locale)) { it.second })
