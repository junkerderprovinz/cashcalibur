package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.words.Language
import cashcalibur.halleluja.design.words.Words
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import java.math.BigDecimal
import java.math.RoundingMode
import java.text.NumberFormat
import java.time.DateTimeException
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.Currency
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.log10
import kotlin.math.roundToLong

private const val MINUS = '\u2212'
private val FIGURES = Regex("""[\d.,]*\d""")
private val locale get() = Words.language.locale
private val german get() = Words.language == Language.German

/** An amount with its figures covered. */
fun covered(sum: String): String = FIGURES.replaceFirst(sum, "•••")

private fun mask(s: String) = (if (Now.hide) covered(s) else s).replace('-', MINUS)

private fun sum(n: BigDecimal, digits: Int, currency: String = Now.currency): String = NumberFormat.getCurrencyInstance(locale).run {
    this.currency = Currency.getInstance(currency)
    maximumFractionDigits = digits
    minimumFractionDigits = minOf(digits, 2)
    roundingMode = RoundingMode.HALF_UP
    val rounded = n.setScale(digits, RoundingMode.HALF_UP)
    val text = format(rounded.abs())
    if (rounded.signum() < 0) "-$text" else text
}

private fun Long.whole() = BigDecimal.valueOf(this, 2)

/** Cents as an amount with both digits after the mark. */
fun money(cents: Long): String = mask(sum(cents.whole(), 2))
fun foreign(cents: Long, currency: String): String = mask(sum(cents.whole(), 2, currency))

/** Cents as an amount without what is after the mark. */
fun euros(cents: Long): String = mask(sum(cents.whole(), 0))

/** Names the cents only where there are some. */
fun exact(cents: Long): String = if (cents % 100 == 0L) euros(cents) else money(cents)
fun signed(cents: Long): String = (if (cents > 0) "+" else "") + money(cents)

/** A price below one shows its first four digits that are not zero, since a coin can cost a fraction of a cent. */
fun price(n: Double): String = mask(sum(BigDecimal.valueOf(n), if (n > 0 && n < 1) 3 - floor(log10(n)).toInt() else 2))

/** A number that is no money, with at most so many [digits] after the mark. */
fun number(n: Double, digits: Int = 0): String = NumberFormat.getNumberInstance(locale).apply { maximumFractionDigits = digits }.format(n)
fun coins(n: Double, sign: String): String = "${mask(NumberFormat.getNumberInstance(locale).apply { maximumFractionDigits = 8 }.format(n))} $sign"

/** The sign of the main currency. */
fun currencySign(): String = Currency.getInstance(Now.currency).getSymbol(locale)
fun currencyName(): String = Currency.getInstance(Now.currency).getDisplayName(locale)

/** Cents from a sum of another kind, such as pieces at a price. */
fun cents(n: Double): Long = (n * 100).roundToLong()

/** Another person can have stored a day that no calendar has. */
private fun day(iso: String): LocalDate? = try {
    LocalDate.parse(iso)
} catch (e: DateTimeException) {
    null
}

private fun fmt(iso: String, inEnglish: String, inGerman: String): String =
    day(iso)?.format(DateTimeFormatter.ofPattern(if (german) inGerman else inEnglish, locale)) ?: t("unknown")

/** Past years are named, the running one goes without saying. */
private fun past(iso: String) = if (iso < Now.year) " yyyy" else ""

fun longDay(iso: String): String = past(iso).let { fmt(iso, "EEEE d MMMM$it", "EEEE, d. MMMM$it") }
fun shortDay(iso: String): String = past(iso).let { fmt(iso, "d MMMM$it", "d. MMMM$it") }
fun tinyDay(iso: String): String {
    val (month, day) = iso.substring(5, 7).toInt() to iso.substring(8).toInt()
    return if (german) "$day.$month." else "$day/$month"
}

fun monthName(ym: String): String = past(ym).let { fmt("$ym-01", "LLLL$it", "LLLL$it") }

/** Months ahead can lie years away, so any year but this one is named. */
fun farMonth(ym: String): String = (if (ym.take(4) == Now.year) "" else " yyyy").let { fmt("$ym-01", "LLLL$it", "LLLL$it") }
fun farDay(iso: String): String = fmt(iso, "d MMMM yyyy", "d. MMMM yyyy")
fun monthShort(ym: String): String = fmt("$ym-01", "LLLL", "LLLL").take(3)

fun daysBetween(a: String, b: String): Int = (day(a) to day(b)).let { (from, to) -> if (from == null || to == null) 0 else ChronoUnit.DAYS.between(from, to).toInt() }

fun relativeDay(iso: String): String = when (daysBetween(Now.today, iso)) {
    0 -> t("Today")
    -1 -> t("Yesterday")
    1 -> t("Tomorrow")
    else -> longDay(iso)
}

/** A moment the way somebody would say it. */
fun ago(moment: String, now: Long = System.currentTimeMillis()): String {
    val at = Instant.parse(moment)
    val minutes = ChronoUnit.MINUTES.between(at, Instant.ofEpochMilli(now)).toInt()
    if (minutes < 2) return t("just now")
    if (minutes < 60) return t("{n} minutes ago", "n" to minutes)
    val here = at.atZone(ZoneId.systemDefault())
    val day = here.toLocalDate().toString()
    val time = here.format(DateTimeFormatter.ofPattern("HH:mm", locale))
    val days = daysBetween(day, Now.today)
    return if (days <= 0) t("today, {time}", "time" to time) else if (days == 1) t("yesterday, {time}", "time" to time) else t("on {day}", "day" to shortDay(day))
}

/** The size of a file as systems with units of a thousand show it. */
fun fileSize(bytes: Long): String =
    if (bytes < 1_000_000) "${(bytes + 999) / 1000} KB" else "${NumberFormat.getNumberInstance(locale).apply { maximumFractionDigits = 1 }.format(bytes / 1e6)} MB"

fun count(n: Int): String = plural(n, "1 transaction", "{n} transactions")

/** Names in a row, such as "Ada, Ben and Cleo". */
fun joined(names: List<String>): String = when (names.size) {
    0 -> ""
    1 -> names[0]
    else -> names.dropLast(1).joinToString(", ") + (if (german) " und " else " and ") + names.last()
}

private const val GROUPS = """[1-9]\d{0,2}"""
private val GERMAN = Regex("""-?(\d*|$GROUPS(\.\d{3})+)(,\d*)?""")
private val ENGLISH = Regex("""-?(\d*|$GROUPS(,\d{3})+)(\.\d*)?""")
private val RATE = Regex("""\d*[.,]?\d*""")

/**
 * Reads a typed amount. The mark that groups thousands in the language of the app does so where it can, as in 1.250 in
 * German, and is the decimal mark in 12.50. Nothing where the marks fit neither way, and zero for an empty field.
 */
fun toNumber(typed: String): BigDecimal? {
    if (typed.isEmpty()) return BigDecimal.ZERO
    val ways = listOf(GERMAN to { typed.replace(".", "").replace(',', '.') }, ENGLISH to { typed.replace(",", "") })
    return (if (german) ways else ways.reversed()).firstOrNull { (way) -> way.matches(typed) }?.second?.invoke()?.toBigDecimalOrNull()
}

/** The cents of a typed amount. */
fun toCents(typed: String): Long? = toNumber(typed)?.setScale(2, RoundingMode.HALF_UP)?.unscaledValue()?.takeIf { it.bitLength() < 54 }?.toLong()

/** Reads a percentage, which has no thousands. */
fun toRate(typed: String): Double? = if (typed.isEmpty()) 0.0 else typed.takeIf(RATE::matches)?.replace(',', '.')?.toDoubleOrNull()

fun plainAmount(cents: Long): String = cents.whole().toPlainString().let { if (german) it.replace('.', ',') else it }

/** An amount as somebody would type it. */
fun asTyped(cents: Long): String = plainAmount(cents).removeSuffix(if (german) ",00" else ".00")

private val AMOUNT = Regex("""[\d.,]*\d[\d.,]*""")
private val NOISE = Regex("[-+\u2212\u00a0\u202f\\s]")

/** Whether a search means this amount, with or without its sign, its currency and the dots between thousands. */
fun hasAmount(search: String, cents: Long): Boolean {
    val typed = search.uppercase().replace(NOISE, "").replaceFirst(currencySign().uppercase(), "")
    if (!AMOUNT.matches(typed)) return false
    val n = abs(cents)
    if (toNumber(typed)?.compareTo(n.whole()) == 0) return true
    val grouped = NumberFormat.getNumberInstance(locale).apply { minimumFractionDigits = 2 }.format(n.whole())
    return typed in plainAmount(n) || typed in grouped
}

/** A day of the month as people say it, such as the 22nd. */
fun nth(day: Int): String = when {
    german -> "$day."
    day % 100 in 11..13 -> "${day}th"
    else -> day.toString() + when (day % 10) { 1 -> "st"; 2 -> "nd"; 3 -> "rd"; else -> "th" }
}
