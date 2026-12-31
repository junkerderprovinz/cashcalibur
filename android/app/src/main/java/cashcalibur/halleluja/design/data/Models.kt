package cashcalibur.halleluja.design.data

import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.JsonDecoder
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonEncoder
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonPrimitive

/** The name of the category for money that comes in, as it is stored. */
const val INCOME = "Einkommen"

/** The name of the category for moves between own accounts, as it is stored. */
const val TRANSFER = "Umbuchung"
const val CASH = "Bargeldabhebung"

/** One of several parts a booking was divided into: the id and the amount of the whole. */
@Serializable
data class SplitOf(val id: String, val sum: Long)

@Serializable
data class Idea(val category: String, val sub: String? = null)

/**
 * A booking on an account. Sums are in cents. [route] holds both accounts of a transfer, null for one the person
 * does not see. [note] is the person's own, empty where they removed the assistant's. [refundOf] and [project] are
 * empty where the person said there is none.
 */
@Serializable
data class Booking(
    val id: String,
    val day: String,
    val name: String = "",
    val amount: Long,
    val raw: Long? = null,
    val currency: String? = null,
    val category: String? = null,
    val sub: String? = null,
    val account: String = "",
    val contract: String? = null,
    val note: String? = null,
    val purpose: String? = null,
    val hint: String? = null,
    val aside: Boolean = false,
    val own: Boolean = false,
    val route: List<String?>? = null,
    val fix: Boolean = false,
    val split: SplitOf? = null,
    val refundOf: String? = null,
    val project: String? = null,
    val art: String? = null,
    val hintArt: String? = null,
    val receipt: Boolean = false,
    val guarantee: String? = null,
    val tax: Boolean? = null,
    val others: Long? = null,
    val idea: Idea? = null,
    val position: String? = null,
)

/** What is expected within the next weeks. [due] is its regular day, which lies before [day] once it is late. */
@Serializable
data class Expected(
    val day: String,
    val due: String = "",
    val name: String,
    val amount: Long,
    val category: String? = null,
    val sub: String? = null,
    val contract: String? = null,
    val account: String? = null,
) {
    val id: String get() = "$day $name"
}

@Serializable
data class Sub(val name: String, val art: String? = null, val tax: Boolean? = null)

/** What a category does with money that does not count as spent. */
@Serializable
enum class Kind {
    @SerialName("in") In,
    @SerialName("save") Save,
    @SerialName("move") Move,
}

/** [hue] is a place in the palette or a colour of its own as a hex. [words] tell the assistant what belongs here. */
@Serializable
data class Category(
    val id: String? = null,
    val name: String,
    val limit: Long? = null,
    val tax: Boolean? = null,
    val art: String? = null,
    val hue: JsonPrimitive = JsonPrimitive(0),
    val subs: List<Sub> = emptyList(),
    val kind: Kind? = null,
    val words: String = "",
)

/** Coins on an account, written as a pair of sign and amount. */
@Serializable(with = HeldSerializer::class)
data class Held(val sign: String, val amount: Double)

object HeldSerializer : KSerializer<Held> {
    override val descriptor: SerialDescriptor = JsonElement.serializer().descriptor

    override fun deserialize(decoder: Decoder): Held {
        val pair = (decoder as JsonDecoder).decodeJsonElement().jsonArray
        return Held(pair[0].jsonPrimitive.content, pair[1].jsonPrimitive.double)
    }

    override fun serialize(encoder: Encoder, value: Held) = (encoder as JsonEncoder).encodeJsonElement(
        buildJsonArray {
            add(JsonPrimitive(value.sign))
            add(JsonPrimitive(value.amount))
        },
    )
}

/**
 * An account. One without a [bank] is kept by hand, and [connected] is off where the bank has stopped bringing it.
 * [holder] is the person it belongs to. Only they are told in [shared], [asked] and [declined] who else sees it.
 * [meant] is what others have put aside on it. [withheld] keeps the assistant away from it. [kind] is one of giro,
 * sparen, depot, krypto and bar, [sort] what the person said it is.
 */
@Serializable
data class Account(
    val id: String,
    val holder: String = "",
    val shared: List<String> = emptyList(),
    val asked: List<String> = emptyList(),
    val declined: List<String> = emptyList(),
    val name: String,
    val bank: String? = null,
    val connected: Boolean = false,
    val balance: Long = 0,
    val meant: Long? = null,
    val rates: Map<String, Double> = emptyMap(),
    val kind: String = "giro",
    val sort: String? = null,
    val coins: List<Held> = emptyList(),
    val address: String? = null,
    val art: String? = null,
    val archived: Boolean = false,
    val withheld: Boolean = false,
)

/** An account that the person in [from] would like to show. */
@Serializable
data class Offer(val account: String, val name: String, val from: String)

/** What is paid between an own account and one that somebody else shares. [moves] is null until somebody has said whether those are transfers. */
@Serializable
data class Crossing(val account: String, val other: String, val moves: Boolean? = null, val bookings: List<String> = emptyList())

/** [via] is the way it comes in, [until] the day the access has to be allowed again. One that is [givenUp] waits for the person. */
@Serializable
data class Bank(
    val name: String,
    val via: String = "",
    val until: String? = null,
    val synced: String? = null,
    val trouble: String? = null,
    val loading: Boolean = false,
    val givenUp: Boolean = false,
)

@Serializable
data class Coin(val name: String, val price: Double, val at: String = "")

/** The months of a payout and what one piece brings each time. */
@Serializable
data class Pays(val months: List<Int> = emptyList(), val each: Double = 0.0)

@Serializable
data class Position(
    val id: String,
    val account: String,
    val name: String,
    val isin: String = "",
    val pieces: Double,
    val price: Double,
    val paid: Double? = null,
    val pays: Pays = Pays(),
)

@Serializable
data class Feed(val key: String, val amount: Long)

@Serializable
data class Saver(val person: String, val saved: Long, val day: String? = null)

/** What everybody who saves for a common goal knows of the others. It is reached in the month [end]. */
@Serializable
data class Joint(val owner: String, val people: List<Saver> = emptyList(), val end: String? = null)

/** Money put aside for something, as a part of what lies on an account. [feeds] are the recurring bookings that add to it. */
@Serializable
data class Goal(
    val id: String,
    val name: String,
    val art: String = "",
    val target: Long,
    val saved: Long = 0,
    val monthly: Long = 0,
    val account: String? = null,
    val feeds: List<Feed> = emptyList(),
    val joint: Joint? = null,
)

/** A payment on top of the rate. [mode] is less, which keeps the end, or sooner, which keeps the rate. */
@Serializable
data class Extra(val day: String, val amount: Long, val mode: String)

@Serializable
data class Debit(val name: String, val amount: Long, val day: String, val category: String? = null, val sub: String? = null)

/** [rate] is the interest of a year in percent, [pay] the first monthly payment and [from] its month. [debits] are what it can be tied to for as long as none of its own is known. */
@Serializable
data class Loan(
    val id: String,
    val name: String,
    val art: String = "",
    val sum: Long,
    val rate: Double,
    val pay: Long,
    val from: String,
    val extras: List<Extra> = emptyList(),
    val debits: List<Debit>? = null,
    val theirs: Boolean = false,
)

/** Bookings of any category that belong together. Those with one of the [words] come in by themselves, with [early] also from before its first day. */
@Serializable
data class Project(
    val id: String,
    val name: String,
    val art: String = "",
    val from: String,
    val to: String,
    val budget: Long? = null,
    val words: List<String> = emptyList(),
    val early: Boolean = false,
    val theirs: Boolean = false,
)

@Serializable
data class Before(val amount: Long, val until: String)

@Serializable
data class Papers(val customer: String? = null, val number: String? = null, val company: String? = null, val street: String? = null, val town: String? = null)

@Serializable
data class Portion(val person: String, val amount: Long)

/**
 * A recurring booking. One that is only offered has no [id]. [amount] is what one debit takes and [every] how many
 * months lie between two. [reserve] puts a yearly one aside month by month, and [saved] is what that has come to.
 * [next] is the regular day of the next debit, which is missing after the last one. [with] says who bears how much.
 */
@Serializable
data class Contract(
    val id: String? = null,
    val name: String,
    val amount: Long,
    val before: Before? = null,
    val day: Int = 1,
    val category: String? = null,
    val sub: String? = null,
    val from: String = "",
    val until: String? = null,
    val every: Int? = null,
    val reserve: Boolean? = null,
    val saved: Long? = null,
    val next: String? = null,
    val start: String? = null,
    val term: Int? = null,
    val notice: String = "",
    val remind: Boolean = false,
    val remindIn: String? = null,
    val remindFrom: String? = null,
    val papers: Papers? = null,
    val account: String? = null,
    val with: List<Portion>? = null,
    val theirs: Boolean = false,
    val fitting: List<String> = emptyList(),
)

/** Who fills in a category by itself: every booking whose name contains [name] or one of the words in [also]. */
@Serializable
data class Rule(val id: String, val name: String, val also: List<String> = emptyList(), val category: String, val sub: String? = null, val by: String = "du")

/** Somebody who uses this server. [joined] is false until the invitation is accepted. [photo] names their picture and changes with every new one. */
@Serializable
data class Person(
    val id: String,
    val name: String,
    val owner: Boolean = false,
    val joined: Boolean = true,
    val figure: Map<String, String>? = null,
    val photo: String? = null,
)

@Serializable
data class Me(val id: String = "", val name: String = "", val owner: Boolean = true)

/** Something one person paid for several. */
@Serializable
data class Expense(
    val id: String,
    val day: String,
    val name: String,
    val amount: Long,
    val payer: String,
    val art: String? = null,
    val mine: Long = 0,
    val booking: String? = null,
    val with: List<Portion> = emptyList(),
)

@Serializable
data class Transfer(val from: String, val to: String, val amount: Long)

/** Money that went from one to the other, with the booking it arrived with for whoever got it. */
@Serializable
data class Settlement(val id: String, val from: String, val to: String, val amount: Long, val day: String, val booking: String? = null)

/** What people pay for each other, and the transfers that would make everybody even. */
@Serializable
data class Pot(val expenses: List<Expense> = emptyList(), val transfers: List<Transfer> = emptyList(), val settlements: List<Settlement> = emptyList())

@Serializable
data class Worth(val month: String, val value: Long)

/** Who the letters are from. */
@Serializable
data class Sender(val name: String = "", val street: String = "", val town: String = "")

@Serializable
data class Period(val kind: String = "month", val from: String = "", val to: String = "")

@Serializable
data class WidgetPrefs(val shows: String = "free", val hide: Boolean = false, val period: Period = Period())

/** What a person arranged for themselves. The server keeps it, so every device shows it. */
@Serializable
data class Prefs(
    val cards: List<String> = CARDS,
    val hidden: List<String> = MORE_CARDS,
    val dense: Boolean = false,
    val settings: List<String> = emptyList(),
    val seen: List<String> = emptyList(),
    val notify: Map<String, Boolean> = NOTIFY,
    val me: Sender = Sender(),
    val widget: WidgetPrefs = WidgetPrefs(),
    val searched: List<String> = emptyList(),
) {
    companion object {
        val CARDS = listOf("vermoegen", "ki", "grenzen", "offen", "kommt", "kasse", "ziele", "kredite", "jahr", "monat", "wofuer", "zuletzt", "fristen", "projekte", "dividenden")

        /** Off until somebody wants them. */
        val MORE_CARDS = listOf("monat", "wofuer", "zuletzt", "fristen", "projekte", "dividenden")
        val NOTIFY = mapOf("low" to true, "limit" to true, "price" to true, "access" to true, "review" to false, "pot" to false)
    }
}

/** The assistant and what it may do. Whoever was invited learns with [offered] whether they could switch it on. */
@Serializable
data class Ki(
    val on: Boolean = false,
    val offered: Boolean? = null,
    val service: String? = null,
    val address: String = "",
    val model: String = "",
    val hasKey: Boolean = false,
    val ask: Boolean = true,
    val review: Boolean = true,
    val sort: Boolean = true,
    val notes: Boolean = true,
    val receipts: Boolean = true,
    val finds: Boolean = true,
    val saving: Boolean = true,
    val entry: Boolean = true,
)

/** What the server knows. Bookings come as changes since the revision that was asked for unless [full] is set, everything else comes whole. */
@Serializable
data class Reply(
    val rev: Long,
    val full: Boolean = false,
    val today: String,
    val currency: String = "EUR",
    val person: Me,
    val bookings: List<Booking> = emptyList(),
    val gone: List<String> = emptyList(),
    val accounts: List<Account> = emptyList(),
    val crossings: List<Crossing> = emptyList(),
    val banks: List<Bank> = emptyList(),
    val categories: List<Category> = emptyList(),
    val contracts: List<Contract> = emptyList(),
    val candidates: List<Contract> = emptyList(),
    val rules: List<Rule> = emptyList(),
    val goals: List<Goal> = emptyList(),
    val loans: List<Loan> = emptyList(),
    val projects: List<Project> = emptyList(),
    val positions: List<Position> = emptyList(),
    val coins: Map<String, Coin> = emptyMap(),
    val upcoming: List<Expected> = emptyList(),
    val worth: List<Worth> = emptyList(),
    val people: List<Person> = emptyList(),
    val offers: List<Offer> = emptyList(),
    val pot: Pot? = null,
    val consent: String? = null,
    val prefs: Prefs = Prefs(),
    val ki: Ki = Ki(),
    val backups: JsonObject? = null,
    val locked: Boolean = false,
)

private val NEWEST = compareByDescending<Booking> { it.day }.thenByDescending { it.id.toLongOrNull() ?: 0L }

/** This reply with the bookings of [old] it only told the changes of. */
fun Reply.over(old: Reply?): Reply {
    val known = if (full || old == null) emptyList() else old.bookings
    val merged = if (bookings.isEmpty() && gone.isEmpty() && !full) {
        known
    } else {
        val all = known.associateByTo(LinkedHashMap()) { it.id }
        gone.forEach(all::remove)
        bookings.forEach { all[it.id] = it }
        all.values.sortedWith(NEWEST)
    }
    val cards = prefs.cards.filter { it in Prefs.CARDS } + Prefs.CARDS.filter { it !in prefs.cards }
    return copy(full = true, bookings = merged, gone = emptyList(), prefs = prefs.copy(cards = cards))
}
