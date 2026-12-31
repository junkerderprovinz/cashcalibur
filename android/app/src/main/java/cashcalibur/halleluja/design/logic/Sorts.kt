package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.words.t

/** What the wealth is split into. [hue] is its place in the palette, or nothing for a grey one. */
enum class Share(val hue: Int?) {
    Giro(5), Card(0), Prepaid(4), Cash(6), Savings(7), Pension(2), Depot(3), Crypto(1), Other(null);

    val label: String
        get() = when (this) {
            Giro -> t("Current account")
            Card -> t("Credit card")
            Prepaid -> t("Online and prepaid")
            Cash -> t("Cash")
            Savings -> t("Savings")
            Pension -> t("Pensions")
            Depot -> t("Investment account")
            Crypto -> t("Crypto")
            Other -> t("Other")
        }
}

/** Everything an account can be said to be, by the name it is stored under. Coins have their own way in. */
enum class Sort(val id: String, val share: Share, val art: String) {
    Current("giro", Share.Giro, "z-bank"),
    Joint("gemeinschaft", Share.Giro, "p-familie"),
    Business("geschaeft", Share.Giro, "n-firmenkonto"),
    Children("kinder", Share.Giro, "kinder"),
    CreditCard("kreditkarte", Share.Card, "karte-kreditkarte"),
    Prepaid("guthabenkarte", Share.Prepaid, "z-gutschein"),
    Online("online", Share.Prepaid, "karte-paypal"),
    Cash("bargeld", Share.Cash, "boerse"),
    Instant("tagesgeld", Share.Savings, "a-tagesgeld"),
    Fixed("festgeld", Share.Savings, "a-festgeld"),
    Savings("sparkonto", Share.Savings, "sparen"),
    Passbook("sparbuch", Share.Savings, "sparen"),
    HomeSavings("bausparen", Share.Savings, "a-bausparen"),
    Employee("vl", Share.Savings, "a-betrieb"),
    Depot("depot", Share.Depot, "depot"),
    Pension("rente", Share.Pension, "a-rente"),
    Life("leben", Share.Pension, "v-familie"),
    Deposit("kaution", Share.Other, "l-kaution"),
    Lent("verliehen", Share.Other, "n-handschlag"),
    Other("sonstiges", Share.Other, "z-kiste");

    val label: String
        get() = when (this) {
            Current -> t("Current account")
            Joint -> t("Joint account")
            Business -> t("Business account")
            Children -> t("Children's account")
            CreditCard -> t("Credit card")
            Prepaid -> t("Prepaid card")
            Online -> t("Online account such as PayPal")
            Cash -> t("Cash")
            Instant -> t("Instant-access savings")
            Fixed -> t("Fixed-term deposit")
            Savings -> t("Savings account")
            Passbook -> t("Passbook savings")
            HomeSavings -> t("Home savings contract")
            Employee -> t("Employee savings scheme")
            Depot -> t("Investment account")
            Pension -> t("Retirement savings")
            Life -> t("Life insurance")
            Deposit -> t("Rental deposit")
            Lent -> t("Money lent")
            Other -> t("Other")
        }

    companion object {
        /** The choice in runs, so that nobody has to read all of it. */
        val runs: List<Pair<String, List<Sort>>>
            get() = listOf(
                t("For everyday") to listOf(Current, Cash, CreditCard, Joint, Business, Children, Online),
                t("For saving") to listOf(Instant, Fixed, Savings, Passbook, HomeSavings, Employee, Depot),
                t("For later and everything else") to listOf(Pension, Life, Deposit, Lent, Prepaid, Other),
            )
        private val WORDS = listOf(
            Prepaid to "guthabenkarte|prepaid",
            CreditCard to "kreditkarte|credit card|american express",
            Online to "paypal|skrill",
            HomeSavings to "bauspar",
            Fixed to "festgeld|termingeld",
            Instant to "tagesgeld",
            Deposit to "kaution",
            Employee to "vermögenswirksam",
            Pension to "altersvorsorge|riester|rürup",
            Life to "lebensversicherung",
            Lent to "verliehen",
            Depot to "^(?!.*verrechnung).*depot",
            Passbook to "sparbuch",
            Savings to "spar|rücklage|notgroschen",
            Business to "geschäftskonto",
            Joint to "gemeinschaftskonto",
            Children to "kinderkonto|taschengeld",
            Current to "giro",
        ).map { (sort, words) -> sort to Regex(words) }

        /** The sort a name makes plain, by the same words as on the server. A Sparkasse or a Sparda-Bank does not make it savings. */
        fun guess(name: String): Sort? {
            val bare = name.lowercase().replaceFirst("bausparkasse", "bauspar").replace("sparkasse", "").replace("sparda", "")
            return WORDS.find { (_, words) -> words.containsMatchIn(bare) }?.first
        }
    }
}

const val CRYPTO = "krypto"

/** The sort to show for an account without coins. Where nothing tells, it is the plain one of its kind. */
val Account.said: Sort
    get() = Sort.entries.find { it.id == sort } ?: when (kind) {
        "sparen" -> Sort.Savings
        "depot" -> Sort.Depot
        "bar" -> Sort.Cash
        else -> Sort.Current
    }

val Account.share: Share get() = if (kind == CRYPTO) Share.Crypto else said.share

/** How well money can be spent from an account, the best first. Nothing for what never pays for the everyday, such as a credit card, which only owes. */
val Account.everyday: Int?
    get() = if (kind == CRYPTO) null else when (said) {
        Sort.Current, Sort.Joint -> 0
        Sort.Business, Sort.Prepaid, Sort.Online -> 1
        Sort.Cash, Sort.Other, Sort.Instant, Sort.Savings, Sort.Passbook -> 2
        else -> null
    }
