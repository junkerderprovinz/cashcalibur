package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.words.t

private const val B58 = "[1-9A-HJ-NP-Za-km-z]"

/** A chain a wallet can be looked up on. [bank] is the name its accounts are kept under. */
enum class Chain(val coin: String, val bank: String, shape: String) {
    Bitcoin("Bitcoin", "Bitcoin-Adresse", "bc1[0-9a-z]{20,}|BC1[0-9A-Z]{20,}|[13]$B58{25,34}|[xyz]pub$B58{60,}"),
    Ethereum("Ethereum", "Ethereum-Adresse", "0x[0-9a-fA-F]{40}"),
    Litecoin("Litecoin", "Litecoin-Adresse", "ltc1[0-9a-z]{20,}|LTC1[0-9A-Z]{20,}|[LM]$B58{25,34}"),
    Solana("Solana", "Solana-Adresse", "$B58{32,44}");

    private val shape = Regex(shape)

    companion object {
        /** The chain an address belongs to, read from its shape. QR codes often hold it in capitals, which Solana would take for its own. */
        fun of(address: String): Chain? = entries.find { it.shape.matches(address.trim()) }
    }
}

private val KEY = Regex("[5KL]$B58{50,51}|(0x)?[0-9a-fA-F]{64}")
private val PRIVATE = Regex("^[xyz]prv")
private val MANY = Regex("^[xyz]pub")
private val GAP = Regex("""\s+""")
private const val WORDS = 6

/** A private key or the words of a wallet. Whoever has them can spend the money, so they are turned away. */
fun isSecret(typed: String): Boolean = typed.trim().let { PRIVATE.containsMatchIn(it) || KEY.matches(it) || it.split(GAP).size >= WORDS }

/** Whether a key stands for every address of a wallet. */
fun isMany(typed: String): Boolean = MANY.containsMatchIn(typed.trim())

/** What to allow for a key at an exchange, as the exchange calls it. */
val Exchange.rights: String
    get() = when (id) {
        "binance" -> t("“Enable Reading”")
        "bitpanda" -> t("“Balance” and “Trading”")
        "coinbase" -> t("“View”")
        "kraken" -> t("“Query Funds” and “Query Ledger Entries”")
        else -> t("reading")
    }

/** Whether an exchange hands out a secret beside its key, and a passphrase as well. */
val Exchange.hasSecret: Boolean get() = id != "bitpanda"
val Exchange.hasPhrase: Boolean get() = id in setOf("bitget", "kucoin", "okx")

val Exchange.hint: String? get() = if (id == "kraken") t("Kraken calls the API secret “Private Key”.") else null

private val FRAME = Regex("-----[^-]+-----")

/** The inside of a PEM key, since a field of one line runs its frame together with it. */
fun bareKey(typed: String): String = typed.replace(FRAME, "").trim()
