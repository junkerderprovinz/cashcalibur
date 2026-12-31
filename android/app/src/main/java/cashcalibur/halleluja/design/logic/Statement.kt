package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.words.plural
import kotlinx.serialization.Serializable

/** A table whose columns nobody could make out, with its first lines. */
@Serializable
data class Table(val columns: List<String>, val sample: List<List<String>>)

/** What the server read in a statement before anything is taken over. [account] is the one it belongs to, where its IBAN is known here. */
@Serializable
data class Statement(
    val count: Int = 0,
    val from: String? = null,
    val to: String? = null,
    val skipped: Int = 0,
    val account: String? = null,
    val unclear: Table? = null,
)

/** Lets the person check the days, since some files do not say whether the day or the month comes first. */
fun contents(seen: Statement): String {
    val days = arrayOf("from" to farDay(seen.from.orEmpty()), "to" to farDay(seen.to.orEmpty()))
    val said = plural(
        seen.count,
        "The file has 1 transaction, from {from}.",
        if (seen.from == seen.to) "The file has {n} transactions, from {from}." else "The file has {n} transactions, from {from} to {to}.",
        *days,
    )
    return if (seen.skipped == 0) said else "$said ${plural(seen.skipped, "I can't read one line, so it will be missing.", "I can't read {n} lines, so they will be missing.")}"
}

/** What a column of a table can hold. The server cannot do without the ones that are not [free]. */
enum class Role(val free: Boolean = false) { Day, Amount, Name, Purpose(free = true), Category(free = true) }

/** The places of the columns as the server wants to hear of them for a statement: day, amount, name and purpose. */
fun inOrder(columns: Map<Role, Int>): String = listOf(Role.Day, Role.Amount, Role.Name, Role.Purpose).joinToString(",") { columns[it]?.toString().orEmpty() }

/** The first line that has something in this column. */
fun Table.example(at: Int): String? = sample.firstNotNullOfOrNull { line -> line.getOrNull(at)?.ifEmpty { null } }
