package cashcalibur.halleluja.design.ui.accounts

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Spot
import cashcalibur.halleluja.design.data.View
import cashcalibur.halleluja.design.logic.cutBy
import cashcalibur.halleluja.design.logic.deleted
import cashcalibur.halleluja.design.logic.joining
import cashcalibur.halleluja.design.logic.leaving
import cashcalibur.halleluja.design.logic.onlyHere
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import kotlinx.serialization.json.JsonObject

/** Leaves the page of an account that is not there any more, for the one that goes on in its place or for all of them. */
private fun View.moveOn(gone: Account, to: Account? = null) {
    if (here != Spot(Page.Account, gone.id)) return
    go(Page.Accounts)
    if (to != null) go(Page.Account, to.id)
}

/** Takes an account out of use, together with what points at it. Tells whether it went through. */
private suspend fun Session.leave(a: Account, command: JsonObject): Boolean {
    attempt { actAll(books.leaving(a, command)) } ?: return false
    view.listing = view.listing.copy(off = view.listing.off - a.id)
    close()
    view.moveOn(a)
    return true
}

internal suspend fun Session.archive(a: Account) {
    val cut = books.cutBy(a)
    if (!leave(a, command("patchAccount", "id" to a.id, "archived" to true))) return
    val name = "name" to named(a.name)
    say(if (cut == null) t("{name} is in the archive.", name) else t("{name} is in the archive, {bank} is disconnected.", name, "bank" to named(cut)))
}

/** Deletes an account, and with [along] the contracts that were only paid from it. */
internal suspend fun Session.delete(a: Account, along: Boolean) {
    val cut = books.cutBy(a)
    val bookings = books.data.bookings.count { it.account == a.id }
    val contracts = if (along) books.onlyHere(a).free else 0
    if (leave(a, command("deleteAccount", "id" to a.id, "contracts" to along))) say(deleted(a, bookings, contracts, cut))
}

internal suspend fun Session.join(a: Account, own: Account) {
    attempt { access.confirmed { actAll(joining(a, own, books.data.prefs)) } } ?: return
    close()
    view.moveOn(a, own)
    say(t("{name} now carries on as {own}.", "name" to named(a.name), "own" to named(own.name)))
}

internal suspend fun Session.bringBack(a: Account) {
    if (tell(command("patchAccount", "id" to a.id, "archived" to false))) say(t("{name} is back.", "name" to named(a.name)))
}
