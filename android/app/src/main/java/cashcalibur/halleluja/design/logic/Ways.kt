package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Bank
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.sentence
import cashcalibur.halleluja.design.words.t

/** A field of a [Route]: what the server calls it, and its name on the screen. */
class Asked(val key: String, val label: String, val secret: Boolean)

/** A service that reaches banks where Enable Banking and FinTS do not. */
enum class Route(val id: String, val title: String) {
    SimpleFin("simplefin", "SimpleFIN"),
    LunchFlow("lunchflow", "Lunch Flow"),
    SnapTrade("snaptrade", "SnapTrade"),
    Akahu("akahu", "Akahu"),
    Pluggy("pluggy", "Pluggy"),
    Up("up", "Up"),
    Monobank("monobank", "Monobank");

    /** Which banks it reaches and where the keys come from. */
    val said: String
        get() = when (this) {
            SimpleFin -> t("SimpleFIN reaches banks in the US and Canada. Connect yours at SimpleFIN Bridge and get a setup token there. It only lets the app read.")
            LunchFlow -> t("Lunch Flow reaches banks in the Americas, the UK and parts of Asia. Connect yours there and create an API key.")
            SnapTrade -> t("Create a personal account at SnapTrade. Then connect your investment account there.")
            Akahu -> t("Akahu reaches banks in New Zealand. Create a personal app at Akahu. You'll find both tokens there.")
            Pluggy -> t("Pluggy reaches banks in Brazil. Connect yours in Pluggy Passport and share it there under API access.")
            Up -> t("Up is itself a bank in Australia. You get your personal token in the developer area of Up.")
            Monobank -> t("Monobank is itself a bank in Ukraine. You get your token on the API page of Monobank.")
        }

    /** What it costs. */
    val price: String?
        get() = when (this) {
            SimpleFin -> t("SimpleFIN costs $1.50 a month or $15 a year.")
            LunchFlow -> t("Lunch Flow costs from $34.99 a year. New Zealand and Brazil are covered too.")
            SnapTrade -> t("It's free for your own use, up to 20 connections.")
            Akahu, Pluggy -> t("It's free for your own use.")
            Up, Monobank -> null
        }

    val fields: List<Asked>
        get() = when (this) {
            SimpleFin -> listOf(Asked("token", t("Setup token"), secret = true))
            LunchFlow -> listOf(Asked("key", t("API key"), secret = true))
            SnapTrade -> listOf(Asked("client", t("Client ID"), secret = false), Asked("key", t("Consumer key"), secret = true))
            Akahu -> listOf(Asked("app", t("App token"), secret = true), Asked("user", t("User token"), secret = true))
            Pluggy -> listOf(Asked("client", t("Client ID"), secret = false), Asked("secret", t("Client secret"), secret = true), Asked("item", t("Item ID of the bank"), secret = false))
            Up -> listOf(Asked("token", t("Personal token"), secret = true))
            Monobank -> listOf(Asked("token", t("Token"), secret = true))
        }

    companion object {
        fun of(id: String?): Route? = entries.find { it.id == id }
    }
}

/** How a bank is reached, as it reads within a sentence or by itself. An exchange is named by itself and always reached with a key. */
fun viaOf(b: Bank, alone: Boolean): String = when (b.via) {
    "enable" -> "Enable Banking"
    "fints" -> "FinTS"
    "address" -> if (alone) t("Public address") else t("the public address")
    "up" -> if (alone) t("Token from Up") else t("the token from Up")
    "monobank" -> if (alone) t("Token from Monobank") else t("the token from Monobank")
    else -> Route.of(b.via)?.title ?: if (alone) t("API key") else t("an API key")
}

/** How a bank is doing, in one sentence. */
fun Books.statusOf(b: Bank): String {
    if (b.trouble != null) return sentence(b.trouble)
    val n = accountsAt(b.name).size
    val values = arrayOf("way" to viaOf(b, alone = false), "when" to fetched(b))
    return if (b.loading) plural(n, "1 account via {way}, older transactions are still coming in", "{n} accounts via {way}, older transactions are still coming in", *values)
    else plural(n, "1 account via {way}, last update {when}", "{n} accounts via {way}, last update {when}", *values)
}

private val LOST = setOf("access_missing", "enable_missing")

/** Without its access a bank has to be picked again. The server knows it by its accounts and adds nothing twice. */
val Bank.isLost: Boolean get() = trouble in LOST
