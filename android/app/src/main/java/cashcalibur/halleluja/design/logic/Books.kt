package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Bank
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Expected
import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.data.Position
import cashcalibur.halleluja.design.data.Reply
import cashcalibur.halleluja.design.data.Rule
import cashcalibur.halleluja.design.words.bothNames
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import kotlin.math.roundToLong
import kotlinx.serialization.Serializable

/** What the filter calls bookings without a category, corrections, and those that lie right in a category. */
const val NO_CATEGORY = "Ohne Kategorie"
const val CORRECTION = "Korrektur"
const val WHOLE = "Ohne Unterkategorie"

/** What a list of bookings is cut to. */
data class Filter(
    val category: String? = null,
    val sub: String? = null,
    val month: String? = null,
    val range: Range? = null,
    val guarantee: Boolean = false,
    val tax: Boolean = false,
) {
    val active: Boolean get() = this != NONE

    companion object {
        val NONE = Filter()
    }
}

/** Which bookings the list shows. The accounts in [off] are switched off, and archived ones only count with [archive]. */
data class Listing(val filter: Filter = Filter.NONE, val find: String = "", val off: Set<String> = emptySet(), val archive: Boolean = false)

@Serializable
data class Place(val category: String?, val sub: String? = null)

/** What the assistant suggests for the bookings [ids] of a [name]. */
data class Suggested(val name: String, val place: Place, val ids: List<String>)

/** A category with what it comes to. Bookings without one count under null. */
data class Part(val name: String?, val sum: Long)

/** A share of the wealth. */
data class Slice(val share: Share, val sum: Long)

/** A note and whether the assistant wrote it. */
data class Note(val text: String, val ki: Boolean)

/** What the main account has left until the salary, and what that is made of. */
data class Free(
    val from: String?,
    val balance: Long,
    val debits: List<Expected>,
    val reserves: List<Contract>,
    val owed: Long,
    val aside: Long,
    val left: Long,
    val days: Int,
    val perDay: Long,
    val atPayday: Long,
)

fun total(list: List<Booking>): Long = list.sumOf { it.amount + (it.others ?: 0) }
fun moved(list: List<Booking>): Long = list.sumOf { it.amount }
fun middle(list: List<Long>): Long? = list.sorted().getOrNull(list.size / 2)

private const val REFUND_DAYS = 60

/** The overview stops here, because somebody else can fill a shared account without end. */
private const val MANY = 100

/** A stored booking can have a day from long before, and the months since then would run into thousands. */
private const val EARLIEST = "1900"

/** The kinds of account money is put aside on. */
private val SAVING = setOf("sparen", "depot", CRYPTO)

/** Everything the pages work out from what the server knows. It is made anew with every answer, so whatever it works out it only has to work out once. */
class Books(val data: Reply) {
    private val byId = data.bookings.associateBy { it.id }
    private val byMonth by lazy { data.bookings.groupBy { it.day.take(7) } }
    private val byName by lazy { data.bookings.groupBy { it.name } }
    private val refunds by lazy { data.bookings.filter { !it.refundOf.isNullOrEmpty() }.groupBy { it.refundOf } }
    private val purchases by lazy { data.bookings.filter(::isPurchase).groupBy { it.name } }
    private val debits by lazy { data.bookings.filter { it.contract != null }.distinctBy { it.contract }.associateBy { it.contract } }
    private val kinds = data.categories.associate { it.name to it.kind }

    private val first by lazy { minOf(data.bookings.lastOrNull { it.day >= EARLIEST }?.day ?: data.today, data.today) }

    /** Every month since the first booking, up to the running one. */
    val history: List<String> by lazy { generateSequence(first.take(7)) { monthAfter(it) }.takeWhile { it <= data.today.take(7) }.toList() }

    /** The last six of them. */
    val months: List<String> get() = history.takeLast(6)

    /** A bank hands out its bookings from some day on, so the first month is often only half there. */
    fun isPartial(month: String): Boolean = month == history.first() && first.substring(8).toInt() > 3

    /** Those of the last six that are over and fully recorded. They decide what counts as usual. */
    val finished: List<String> by lazy { months.filter { it != data.today.take(7) && !isPartial(it) } }
    val firstDay: String get() = "${history.first()}-01"

    /** As far back as somebody may date what they enter. */
    val longAgo: String get() = minOf(firstDay, "${data.today.take(4).toInt() - 10}-01-01")

    fun last(reach: Reach) = Range(reach, "${history.takeLast(reach.months).first()}-01", lastOf(data.today.take(7)))
    fun monthsOf(r: Range): List<String> = history.filter { it >= r.from.take(7) && it <= r.to.take(7) }

    /** The stretch of the same length just before, or null where nothing was recorded yet. */
    fun before(r: Range): Range? {
        if (r.reach == Reach.Own) {
            val from = nextDayOf(r.from, -(daysBetween(r.from, r.to) + 1))
            return if (from < firstDay) null else Range(Reach.Own, from, nextDayOf(r.from, -1))
        }
        val months = monthsOf(r)
        val at = history.indexOf(months.firstOrNull() ?: return null) - months.size
        return if (at < 0) null else Range(Reach.Own, "${history[at]}-01", lastOf(history[at + months.size - 1]))
    }

    /** The days the pages add up: the picked month where it lies in the range, otherwise all of it. */
    fun shown(r: Range, focus: String?): Range = if (focus != null && focus in monthsOf(r)) r.within(focus) else r

    fun booking(id: String?): Booking? = byId[id]
    fun inMonth(month: String): List<Booking> = byMonth[month].orEmpty()
    fun bookingsIn(r: Range): List<Booking> = byMonth.filterKeys { it >= r.from.take(7) && it <= r.to.take(7) }.values.flatten().filter { it.day in r }

    /** The same without those a bank has dated ahead. */
    fun bookedIn(r: Range): List<Booking> = bookingsIn(r).filter { it.day <= data.today }

    /** The contract a booking belongs to. A divided debit carries it on its first part only. */
    fun contractOf(b: Booking): String? = b.contract ?: b.split?.let { booking(it.id)?.contract }

    /** The latest debit of a contract. */
    fun lastDebit(contract: String): Booking? = debits[contract]

    /** Whether nothing else was booked under this name. */
    fun isAlone(b: Booking): Boolean = byName[b.name]?.size == 1

    /**
     * This booking and those that move along with it. A transfer is there once on each account and counts once, and a
     * refund stays with its purchase. Corrections have no name, so nothing ties them together.
     */
    fun alike(own: Booking): List<Booking> {
        val related = if (own.name.isEmpty()) emptyList() else byName.getValue(own.name).filter { it.id != own.id }
        return listOf(own) + related.filter { b ->
            if (own.route != null) routeOf(b) == routeOf(own) && (b.amount < 0) == (own.amount < 0)
            else b.route == null && !b.fix && (b.refundOf.isNullOrEmpty() || booking(b.refundOf)?.name == own.name)
        }
    }

    /** Whether the assistant may look at a booking, which whoever holds its account decides. */
    fun confided(account: String?): Boolean = data.ki.on && account(account)?.withheld != true

    /** The note a booking shows. */
    fun noteOf(b: Booking): Note = when {
        b.note != null -> Note(b.note, false)
        data.ki.on && data.ki.notes && !b.hint.isNullOrEmpty() -> Note(b.hint, true)
        else -> Note("", false)
    }

    /** The category the assistant suggests for a booking without one. */
    fun ideaOf(b: Booking) = if (data.ki.on && data.ki.sort && b.category == null && !b.fix) b.idea else null

    /** What the assistant suggests for all bookings without a category, the most common first. */
    val suggested: List<Suggested> by lazy {
        data.bookings
            .mapNotNull { b -> ideaOf(b)?.let { Triple(b.name, Place(it.category, it.sub), b.id) } }
            .groupBy({ it.first to it.second }, { it.third })
            .map { (key, ids) -> Suggested(key.first, key.second, ids) }
            .sortedWith(compareBy({ -it.ids.size }, { it.name.lowercase() }))
    }

    /** The way of a transfer, such as "Current account > Savings". */
    fun routeOf(b: Booking): String? = b.route?.joinToString(" > ") { id ->
        if (id == null) t("Another account") else account(id)?.name?.let(::named)?.ifEmpty { null } ?: t("Deleted account")
    }

    /** Whether a booking has the word in its name, its place, a note or its amount. The word comes in small letters. */
    fun mentions(b: Booking, word: String): Boolean {
        val said = listOf(nameOf(b)) + bothNames(b.category ?: if (b.fix) null else NO_CATEGORY) + bothNames(b.sub) + noteOf(b).text + b.purpose.orEmpty() + routeOf(b).orEmpty()
        return word in said.joinToString(" ").lowercase() || hasAmount(word, b.amount)
    }

    fun listed(list: Listing): List<Booking> = data.bookings.filter { listed(it, list) }

    private fun listed(b: Booking, list: Listing): Boolean {
        val f = list.filter
        val word = list.find.trim().lowercase()
        return b.account !in list.off && (list.archive || account(b.account)?.archived != true) &&
            (f.category == null || (if (b.fix) CORRECTION else b.category ?: NO_CATEGORY) == f.category) &&
            (f.sub == null || (b.sub ?: WHOLE) == f.sub) &&
            (f.month == null || b.day.startsWith(f.month)) && (f.range == null || b.day in f.range) &&
            (!f.guarantee || isGuaranteed(b)) && (!f.tax || countsForTax(b)) &&
            (word.isEmpty() || mentions(b, word))
    }

    /** What a refund can belong to. */
    private fun isPurchase(b: Booking) = b.amount < 0 && !b.aside && b.contract == null && b.category != null && kindOf(b.category) == null

    /** Everything that came back for a purchase. */
    fun backFor(id: String): List<Booking> = refunds[id].orEmpty()
    fun stillPaid(b: Booking): Long = -b.amount - total(backFor(b.id))

    /** Whether money that came in can belong to a purchase. */
    fun canBeRefund(b: Booking): Boolean = b.amount > 0 && b.route == null && !b.fix && b.position == null && b.sub != "Gehalt"
    private fun fits(b: Booking, purchase: Booking) = purchase.day <= b.day && stillPaid(purchase) >= b.amount

    /** The purchases a refund fits, newest first. It may be only part of what was paid. */
    fun purchasesFor(b: Booking): List<Booking> = data.bookings.filter { isPurchase(it) && fits(b, it) }
    fun refundsFor(p: Booking): List<Booking> = data.bookings.filter { canBeRefund(it) && it.refundOf.isNullOrEmpty() && it.day >= p.day && it.amount <= stillPaid(p) }

    /** The same shop took money in the weeks before. */
    fun refundIdea(b: Booking): Booking? {
        if (!canBeRefund(b) || b.refundOf != null) return null
        val since = nextDayOf(b.day, -REFUND_DAYS)
        return purchases[b.name]?.find { it.day >= since && fits(b, it) }
    }

    /** Money of the last weeks that a shop has probably sent back, with its purchase. */
    val refundIdeas: List<Pair<Booking, Booking>> by lazy {
        val since = nextDayOf(data.today, -REFUND_DAYS)
        data.bookings.asSequence().takeWhile { it.day >= since }.filter { canBeRefund(it) && it.refundOf == null && it.name in purchases }.take(MANY)
            .mapNotNull { b -> refundIdea(b)?.let { b to it } }.toList()
    }

    fun category(name: String?): Category? = data.categories.find { it.name == name }
    fun kindOf(category: String?): Kind? = kinds[category]

    /** The rule a name falls under. */
    fun ruleFor(name: String): Rule? = data.rules.mapNotNull { rule -> heaviest(name, rule.words)?.let { rule to it } }.minWithOrNull(compareBy(BY_WEIGHT) { it.second })?.first

    /** The bookings a rule with these words decides on. Those with a weightier word in another rule belong to that one. */
    fun ruleHits(words: List<String>, id: String?): List<Booking> = data.bookings.filter { b ->
        if (b.contract != null || b.route != null || b.fix || !b.refundOf.isNullOrEmpty()) return@filter false
        val word = heaviest(b.name, words) ?: return@filter false
        data.rules.none { r -> r.id != id && heaviest(b.name, r.words)?.let { BY_WEIGHT.compare(it, word) < 0 } == true }
    }

    fun spending(list: List<Booking>): List<Booking> = list.filter { !it.aside && kindOf(it.category) == null }

    /** Money back lowers what was spent. Income counts up, and moves count although they are no spending. */
    fun spentIn(category: String?, r: Range): Long = spentIn(category, bookedIn(r))

    /** The same for one subcategory, or for what lies right in the category. */
    fun spentIn(category: String?, r: Range, sub: String?): Long = spentIn(category, bookedIn(r).filter { it.sub == sub })

    private fun spentIn(category: String?, list: List<Booking>): Long {
        val kind = kindOf(category)
        val sum = total(list.filter { it.category == category && (kind != null || !it.aside) && (kind != Kind.Move || it.amount < 0) })
        return if (kind == Kind.In) sum else -sum
    }

    fun spentOn(category: String?, month: String): Long = spentIn(category, monthRange(month))

    private fun partsOf(r: Range): List<Part> {
        val booked = bookedIn(r)
        return (data.categories.filter { it.kind == null }.map { it.name } + null).map { Part(it, spentIn(it, booked)) }.sortedByDescending { it.sum }
    }

    /** What went to each category, the most first. */
    fun spentParts(r: Range): List<Part> = partsOf(r).filter { it.sum > 0 }

    /** The categories that got back more than was spent there, with sums below zero. */
    fun backParts(r: Range): List<Part> = partsOf(r).filter { it.sum < 0 }

    /** What a full month usually costs in a category: the median, so one holiday does not count as normal. Nothing while no month is over. */
    fun usual(category: String?): Long? = middle(finished.map { spentOn(category, it) })

    /** The accounts that hold what was put aside. A depot that buys is an everyday one, and its purchases are the savings. */
    val savings: Set<String> by lazy {
        val buying = data.bookings.filter { it.amount < 0 && kindOf(it.category) == Kind.Save }.map { it.account }.toSet()
        data.accounts.filter { it.kind in SAVING && it.id !in buying }.map { it.id }.toSet()
    }

    /** Everything that went off, by the [feedKey] that ties a recurring booking together, the newest first. */
    val payments: Map<String, List<Booking>> by lazy { data.bookings.filter { it.amount < 0 }.groupBy { it.feedKey } }

    /** Money that goes aside every month in the same amount. */
    val standing: List<Standing> by lazy { foundStanding() }

    /** What shares have paid out, with whatever was taken back. */
    val payouts: List<Booking> by lazy { data.bookings.filter { !it.position.isNullOrEmpty() } }

    fun account(id: String?): Account? = data.accounts.find { it.id == id }
    val active: List<Account> get() = data.accounts.filter { !it.archived }
    fun isMine(a: Account): Boolean = a.holder == data.person.id

    /** My accounts that somebody can be shown, and the archived ones that are shared with them already. */
    fun shareable(person: String): List<Account> = data.accounts.filter { isMine(it) && (!it.archived || person in it.given) }

    fun positionsOf(a: Account): List<Position> = data.positions.filter { it.account == a.id }

    /** What still lies in a depot, without the shares that were sold. */
    fun heldIn(a: Account): List<Position> = positionsOf(a).filter { it.pieces != 0.0 }
    fun depotWorth(a: Account): Long = cents(positionsOf(a).sumOf { it.pieces * it.price })
    fun coinPrice(sign: String): Double = data.coins[sign]?.price ?: 0.0
    fun coinsWorth(a: Account): Long = cents(a.coins.sumOf { it.amount * coinPrice(it.sign) })
    fun worthOf(a: Account): Long = a.balance + depotWorth(a) + coinsWorth(a)
    val worth: Long by lazy { active.sumOf(::worthOf) }

    fun isDepot(a: Account): Boolean = a.kind == "depot"

    /** A depot kept by hand has nothing but its value. */
    fun isPlainDepot(a: Account): Boolean = isDepot(a) && a.bank == null && positionsOf(a).isEmpty()

    /** Whether the person can say what an account is. Any other depot and coins are known by what lies in them. */
    fun isSayable(a: Account): Boolean = a.kind != CRYPTO && (!isDepot(a) || isPlainDepot(a))

    private val slices by lazy { active.groupBy { it.share }.map { (share, list) -> Slice(share, list.sumOf(::worthOf)) }.sortedBy { it.share } }

    /** The wealth by the kind of account. An overdrawn one has no share. */
    val worthByKind: List<Slice> get() = slices.filter { it.sum > 0 }
    val overdrawnKinds: List<Slice> get() = slices.filter { it.sum < 0 }

    fun bankOf(a: Account): Bank? = if (a.connected && isMine(a)) data.banks.find { it.name == a.bank } else null

    /** What one of my banks brings. Somebody else can have the same bank. */
    fun accountsAt(bank: String): List<Account> = active.filter { isMine(it) && it.connected && it.bank == bank }

    /** What a booking does to the balance of its account. Foreign money counts at the rate the balance has, so the past does not move with the rate. */
    fun effect(a: Account, b: Booking): Long {
        val rate = a.rates[b.currency]
        return if (b.raw != null && rate != null) (b.raw * rate).roundToLong() else b.amount
    }

    /** The account the salary arrives on, or whatever comes closest to it. */
    val mainAccount: Account? by lazy {
        active.find { it.id == payday.account && (it.everyday != null || isDepot(it)) }
            ?: active.filter { it.everyday != null }.minWithOrNull(compareBy({ !isMine(it) }, { it.everyday }))
    }

    /** Where something comes from or goes to the next time: the account it was last booked on, or the main one where that is unknown or archived. */
    fun homeOf(account: String?): String? = (active.find { it.id == account } ?: mainAccount)?.id

    fun contract(name: String?): Contract? = data.contracts.find { it.name == name }

    /** The day a loan is paid on shows with its first debit. */
    fun dayOpen(c: Contract): Boolean = c.account.isNullOrEmpty() && data.loans.any { it.name == c.name }

    /** The next salary, or the end of the month while none is known. */
    val payday: Expected by lazy {
        val last = dayIn(data.today.take(7), 31)
        data.upcoming.find { it.category == INCOME && it.amount > 0 } ?: Expected(last, last, t("End of the month"), 0)
    }

    /** Without a known salary the money has to last until the end of the month. */
    val paid: Boolean get() = payday.amount > 0

    /** Every debit that is still open before the salary, or up to the last day of the month while none is known. */
    val due: List<Expected> by lazy { data.upcoming.filter { it.amount < 0 && (!paid || it.due < payday.day) } }

    /** Whether an expected debit is only known by its month. */
    fun isVague(b: Expected): Boolean = b.contract != null && contract(b.contract)?.let(::dayOpen) == true
    fun dayOf(b: Expected): String = if (isVague(b)) farMonth(b.day.take(7)) else shortDay(b.day)

    /** Where something expected belongs. A contract goes where it was debited last, and the name decides only where nothing else is known. */
    fun placeOf(b: Expected): Place = placeOf(b.name, b.contract, Place(b.category, b.sub))
    fun placeOf(c: Contract): Place = placeOf(c.name, null, Place(c.category, c.sub))

    private fun placeOf(name: String, contract: String?, own: Place): Place =
        debits[contract]?.takeIf { it.category != null }?.place ?: own.takeIf { it.category != null } ?: byName[name]?.first()?.takeIf { it.category != null }?.place ?: own

    /** What the main account has left until the salary. What goes off elsewhere is paid by the money there. */
    val free: Free by lazy {
        val main = mainAccount
        fun here(account: String?) = homeOf(account) == main?.id
        val debits = due.filter { here(it.account) }
        val reserves = data.contracts.filter { c -> (c.saved ?: 0) != 0L && here(c.account) && debits.none { it.contract == c.name } }
        val balance = main?.balance ?: 0
        val owed = -debits.sumOf { it.amount }
        val aside = reserves.sumOf { it.saved ?: 0 }
        val left = balance - owed - aside
        val days = maxOf(1, daysBetween(data.today, payday.day))
        val spent = -moved(spending(bookedIn(monthRange(data.today.take(7)))).filter { contractOf(it) == null })
        val daily = spent.toDouble() / data.today.substring(8).toInt()
        Free(main?.name, balance, debits, reserves, owed, aside, left, days, (left.toDouble() / days).roundToLong(), (left - daily * days).roundToLong())
    }

    fun isGuaranteed(b: Booking): Boolean = b.guarantee != null && b.guarantee >= data.today

    /** What was bought and is under guarantee for no more than a month, the first to end first. */
    val lastChances: List<Booking> by lazy { data.bookings.filter { isGuaranteed(it) && shift(it.guarantee!!, "1m", -1) <= data.today }.sortedBy { it.guarantee } }

    /** What its category says of a booking. Money that is no spending does not go along with it. */
    fun taxedByCategory(b: Booking): Boolean = !b.aside && category(b.category).let { it?.tax == true || it?.subs?.find { s -> s.name == b.sub }?.tax == true }

    /** Money that came back goes by its purchase. */
    fun countsForTax(b: Booking): Boolean = (booking(b.refundOf) ?: b).let { it.tax ?: taxedByCategory(it) }
}

val Booking.place: Place get() = Place(category, sub)

/** The filter that shows the bookings of these days. */
fun filterOf(r: Range): Filter = if (r.month != null) Filter(month = r.month) else Filter(range = r)

/** A correction has no name of its own. */
fun nameOf(b: Booking): String = b.name.ifEmpty { t("Correction") }

/** Who an account is shared with, whether they have answered or not. */
val Account.given: List<String> get() = shared + asked

val Rule.words: List<String> get() = listOf(name) + also

/** The longest word knows best, and of two as long the first by the alphabet. */
private val BY_WEIGHT = compareByDescending<String> { it.length }.thenBy { it }

private fun heaviest(name: String, words: List<String>) = words.filter { holds(name, it) }.map { it.lowercase() }.minWithOrNull(BY_WEIGHT)

/** Whether the word of a rule is in a name. Up to four letters it has to stand alone there, or "Obi" would be in every "mobil". */
fun holds(name: String, word: String): Boolean {
    val text = name.lowercase()
    val key = word.lowercase()
    if (key.codePointCount(0, key.length) > 4) return key in text
    return generateSequence(text.indexOf(key)) { text.indexOf(key, it + 1) }.takeWhile { it >= 0 }.any { at ->
        text.getOrNull(at - 1)?.isLetterOrDigit() != true && text.getOrNull(at + key.length)?.isLetterOrDigit() != true
    }
}
