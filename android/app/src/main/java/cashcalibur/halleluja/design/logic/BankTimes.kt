package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Bank
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t

/** An access that ends within a week has to be allowed again soon. */
private const val SOON = 7

/** How long the access still lasts, once that is worth a word. */
fun soon(b: Bank): String? {
    val days = daysBetween(Now.today, b.until ?: return null)
    return when {
        days > SOON -> null
        days < 0 -> t("expired")
        days == 0 -> t("ends today")
        else -> plural(days, "1 day left", "{n} days left")
    }
}

/** Troubles that last until the person does something about them. */
private val LOCKED = setOf("access_missing", "access_expired", "access_refused", "pin_wrong", "access_locked", "confirm_needed", "product_missing", "product_refused", "enable_missing")

val Bank.isCut: Boolean get() = trouble in LOCKED

/** A public address needs no access, so there is nothing to renew. */
fun mayRenew(b: Bank): Boolean = b.via != "address" && (b.isCut || soon(b) != null)

/** When a bank was last asked. */
fun fetched(b: Bank, now: Long = System.currentTimeMillis()): String = b.synced?.let { ago(it, now) } ?: t("never")

/** Where the balance of an account is from, with the [bank] that brings it. */
fun balanceFrom(a: Account, bank: Bank?): String = when {
    bank != null -> t("updated {when}", "when" to fetched(bank))
    a.bank == null -> t("entered by you")
    else -> t("no longer connected")
}

/** How the [bank] of an account that came from one is doing, in the few words its card has room for. */
fun accessTo(bank: Bank?): String {
    if (bank == null) return t("no longer connected")
    val soon = soon(bank)
    return if (soon != null) t("Access: {time}", "time" to soon) else if (bank.isCut) t("No access") else fetched(bank)
}
