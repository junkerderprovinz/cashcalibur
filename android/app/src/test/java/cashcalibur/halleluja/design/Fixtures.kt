package cashcalibur.halleluja.design

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Expected
import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.data.Keep
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.data.Me
import cashcalibur.halleluja.design.data.Reply
import cashcalibur.halleluja.design.data.over
import cashcalibur.halleluja.design.logic.Books
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.words.Language
import cashcalibur.halleluja.design.words.Words
import java.io.File

fun asset(name: String): String = File("src/main/assets/words/$name").readText()

fun speak(language: Language) = Words.speak(language, ::asset)

/** The amounts are set with a space that does not break, which no test should have to spell. */
fun String.plain(): String = replace('\u00a0', ' ')

const val TODAY = "2026-12-24"

fun settle(today: String = TODAY) {
    Now.today = today
    Now.currency = "EUR"
    Now.hide = false
}

val SALARY = Expected("2026-12-28", "2026-12-28", "Gehalt", 200_000, INCOME, account = "1")
val EARNED = Category(name = INCOME, kind = Kind.In)

fun account(id: String = "1", name: String = "Girokonto", balance: Long = 0) = Account(id = id, holder = "1", name = name, balance = balance)

fun booking(id: String, name: String, day: String = "2026-12-05", amount: Long = -1000, category: String? = null) =
    Booking(id = id, day = day, name = name, amount = amount, category = category, account = "1")

fun reply(rev: Long = 1, person: Me = Me("1"), full: Boolean = true) = Reply(rev = rev, full = full, today = TODAY, person = person)

/** What the pages work out from this answer on the day of the test. */
fun Reply.books() = Books(copy(today = Now.today).over(null))

class Memory(vararg kept: Pair<String, String>) : Keep {
    val all = mutableMapOf(*kept)
    override fun get(key: String): String? = all[key]
    override fun set(key: String, value: String?) {
        if (value == null) all.remove(key) else all[key] = value
    }
}
