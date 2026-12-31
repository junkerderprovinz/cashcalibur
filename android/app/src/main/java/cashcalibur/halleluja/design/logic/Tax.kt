package cashcalibur.halleluja.design.logic

/** What a year comes to for the tax return in a category. */
data class Gathered(val category: String?, val sum: Long, val count: Int, val receipts: Int)

/** The years there is anything of. */
val Books.taxYears: List<String> get() = history.map { it.take(4) }.distinct()

/** The year most people are at: until the summer that is the last one. */
val Books.usualTaxYear: String get() = shift(data.today, "6m", -1).take(4).takeIf { it in taxYears } ?: data.today.take(4)

/** What counts for the tax return of a year, by category in their usual order. */
fun Books.gathered(year: String): List<Gathered> {
    val lists = data.bookings.filter { it.day.startsWith(year) && countsForTax(it) }.groupBy { it.category }
    return (data.categories.map { it.name } + null).mapNotNull { category ->
        lists[category]?.let { list -> Gathered(category, total(list), list.size, list.count { it.receipt }) }
    }
}
