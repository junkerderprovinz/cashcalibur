package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.words.t
import kotlinx.serialization.Serializable

/** A booking the assistant has taken from a sentence. */
@Serializable
data class Dictated(val name: String? = null, val amount: Long, val category: String? = null, val sub: String? = null, val account: String, val day: String)

/** What it made of the sentence. [missing] is one of amount, account and day. */
@Serializable
data class Understood(val text: String? = null, val entry: Dictated? = null, val missing: String? = null)

/** What to say where no booking came of it. */
val Understood.excuse: String
    get() = when (missing) {
        null -> text?.ifEmpty { null } ?: t("I didn't understand that.")
        "account" -> t("For that I need an account you keep by hand, for cash for example. You can create one under Accounts.")
        "day" -> t("I didn't understand the day. It's best to say it like this: “Add {sign}12 at the bakery on 20 December”.", "sign" to currencySign())
        else -> t("Sure. How much was it, and where? For example “Add {sign}12 at the bakery”.", "sign" to currencySign())
    }
