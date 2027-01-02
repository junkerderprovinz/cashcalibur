package cashcalibur.halleluja.design.data

import cashcalibur.halleluja.design.logic.Place

/** A bank that has just been allowed, and the number of the newest account from before. */
data class Landed(val bank: String, val known: Long)

/** What the assistant or a rule would sort: the [count] bookings of a [name], which now lie in [from]. */
data class Hit(val name: String, val place: Place, val count: Int, val from: String?)

/** The windows of the app. Each names what it is about by its id. */
sealed interface Sheet {
    /** Whether only a button of its own closes it, since what it shows cannot be shown again. */
    val held: Boolean get() = false

    data object Free : Sheet
    data class Add(val monthly: Boolean = false, val account: String? = null) : Sheet
    data class Connect(val way: String? = null, val bank: String? = null, val landed: Landed? = null) : Sheet
    data class KiConnect(val edit: Boolean = false) : Sheet
    data class CategoryEdit(val id: String? = null, val assign: String? = null) : Sheet
    data class SortIn(val id: String, val hits: List<Hit>) : Sheet
    data class KiMonth(val month: String) : Sheet
    data object Filter : Sheet
    data object Bulk : Sheet
    data object Suggestions : Sheet
    data object Widget : Sheet
    data object Range : Sheet
    data object Cards : Sheet
    data object News : Sheet
    data class GoalEdit(val id: String? = null, val feed: String? = null) : Sheet
    data class RuleEdit(val id: String? = null) : Sheet
    data class LoanEdit(val id: String? = null) : Sheet
    data class ProjectEdit(val id: String? = null) : Sheet
    data object Import : Sheet
    data object Tax : Sheet
    data object Invite : Sheet
    data object Backups : Sheet

    /** Asks for the password of a backup, which is one on the server by its name or the file at an address of the phone. */
    data class Unlock(val from: String, val isFile: Boolean) : Sheet
    data class Codes(val had: Boolean, val renewable: Boolean = false, val renewed: Boolean = false) : Sheet
    data object PasswordOff : Sheet
    data class FactorOn(val key: FactorKey) : Sheet
    data object FactorOff : Sheet

    /** Recovery codes that were just made. Those that only [signIn] do not open the data. What they were made for is [said] once somebody has kept them. */
    data class RecoveryCodes(val codes: List<String>, val signIn: Boolean = false, val said: String? = null) : Sheet {
        override val held get() = true
    }

    data class Settle(val from: String, val to: String) : Sheet
    data class Settled(val id: String) : Sheet
    data class Coming(val id: String) : Sheet
    data class PersonCard(val id: String) : Sheet
    data class BookingCard(val id: String) : Sheet
    data class ContractCard(val id: String) : Sheet
    data class Limit(val id: String) : Sheet
    data class PositionCard(val id: String) : Sheet
    data class BankCard(val id: String) : Sheet
    data class AccountCard(val id: String) : Sheet
    data class Balance(val id: String) : Sheet
    data class Cancel(val id: String) : Sheet
    data class Notice(val id: String) : Sheet
    data class Shared(val id: String) : Sheet
    data class Collect(val id: String) : Sheet
    data class OfferCard(val id: String) : Sheet
}
