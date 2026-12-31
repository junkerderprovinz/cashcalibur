package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Spot
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long

/** Something that happened to the money. Two with the same [tag] are one. */
@Serializable
data class Message(val code: String, val tag: String, val values: JsonObject)

class Said(val title: String, val body: String)

private class Missing : Exception()

private fun Message.maybe(key: String): String? = values[key]?.jsonPrimitive?.contentOrNull
private fun Message.text(key: String): String = maybe(key) ?: throw Missing()
private fun Message.day(key: String): String = shortDay(text(key).take(10))
private fun Message.sum(key: String, sign: Int = 1): String = foreign(sign * (values[key] ?: throw Missing()).jsonPrimitive.long, text("currency"))

/** The message in the language of the app, or nothing for one that only a newer app understands. */
fun Message.said(): Said? = try {
    when (code) {
        "low" -> Said(t("Money is getting tight"), t("You'll probably be {sum} short by {day}.", "sum" to sum("left", -1), "day" to day("until")))
        "limit" -> Said(t("Limit for {category} reached", "category" to named(text("category"))), t("You've spent {spent} of {limit} this month.", "spent" to sum("spent"), "limit" to sum("limit")))
        "price" -> Said(t("{contract} has become more expensive", "contract" to text("contract")), t("You now pay {now} instead of {before}.", "now" to sum("amount"), "before" to sum("before")))
        "access" -> Said(t("Bank access is about to expire"), t("The access to {bank} is valid until {day}. After that you need to connect the bank again.", "bank" to text("bank"), "day" to day("until")))
        "remind" -> Said(t("Cancel {contract}?", "contract" to text("contract")), if (maybe("by") == null) t("You wanted to be reminded of this.") else t("You can still cancel until {day}.", "day" to day("by")))
        "guarantee" -> Said(t("A warranty expires soon"), t("{name} is under warranty only until {day}.", "name" to text("name"), "day" to day("until")))
        "pot" -> Said(t("New in the shared pot"), t("{name}: {who} paid {sum}, your share is {mine}.", "name" to text("name"), "who" to text("by"), "sum" to sum("amount"), "mine" to sum("mine")))
        "review" -> Said(t("Your monthly review is here"), t("This is how your {month} went.", "month" to monthName(text("month"))))
        else -> null
    }
} catch (e: Missing) {
    null
}

/** The page the message leads to. */
val Message.spot: Spot
    get() = when (code) {
        "limit" -> maybe("category")?.let { Spot(Page.Category, it) } ?: Spot(Page.Insights)
        "price", "remind" -> Spot(Page.Contracts)
        "access" -> Spot(Page.Accounts)
        "guarantee" -> Spot(Page.Bookings)
        "pot" -> Spot(Page.Pot)
        else -> Spot(Page.Overview)
    }

/** The month a review looks back on. */
val Message.month: String? get() = if (code == "review") maybe("month") else null
