package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.words.bothNames

/** Those whose name, category or amount has to do with what somebody [typed]. */
fun List<Booking>.about(typed: String): List<Booking> {
    val q = typed.trim().lowercase()
    return if (q.isEmpty()) this else filter { b -> q in (listOf(b.name) + bothNames(b.sub) + bothNames(b.category)).joinToString(" ").lowercase() || hasAmount(q, b.amount) }
}
