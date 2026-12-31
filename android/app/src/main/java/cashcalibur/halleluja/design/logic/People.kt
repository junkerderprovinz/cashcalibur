package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Person
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import kotlinx.serialization.json.JsonObject

fun Books.nameOf(p: Person): String = p.name.ifEmpty { if (p.id == data.person.id) t("You") else t("No name") }

/** Where the picture of a person lies on the server, if there is one. */
val Person.portrait: String? get() = photo?.let { "api/people/$id/photo?v=$it" }

/** The person themselves, if they have built a figure. */
val Books.ownFigure: Person? get() = data.people.find { it.id == data.person.id && it.figure != null && it.photo != null }
val Books.others: List<Person> get() = data.people.filter { it.id != data.person.id }

/** The names behind the people who see an account. */
fun Books.seers(shared: List<String>): String = joined(others.filter { it.id in shared }.map { nameOf(it) }).ifEmpty { t("Only me") }

/** The same in words, for the row that leads there. */
fun Books.sharedWith(a: Account): String = when {
    a.asked.isEmpty() -> seers(a.shared)
    a.shared.isEmpty() -> t("Waiting for {people}", "people" to seers(a.asked))
    else -> t("{names}, waiting for {people}", "names" to seers(a.shared), "people" to seers(a.asked))
}

/** What a person has said to these accounts, if that is worth a word. */
fun answerOf(person: String, accounts: List<Account>): String? = when {
    accounts.any { person in it.asked } -> t("Hasn't answered yet")
    accounts.any { person in it.declined } -> t("Doesn't want to see it")
    else -> null
}

/** What there is to say about a person in the list of all: what they see, or what they still have to do. */
fun Books.standingOf(p: Person): String {
    if (p.id == data.person.id) return if (p.name.isEmpty()) t("Name and picture") else t("That's you")
    if (!p.joined) return t("Invited, but not here yet")
    val seen = data.accounts.filter { p.id in it.shared }
    return when {
        seen.size > 1 -> t("Sees {account} and {n} more", "account" to named(seen[0].name), "n" to seen.size - 1)
        seen.size == 1 -> t("Sees {account}", "account" to named(seen[0].name))
        data.accounts.any { p.id in it.asked } -> t("Hasn't answered yet")
        else -> t("Sees nothing of yours")
    }
}

/** The list without [id] where it was in it, and else with it. */
fun List<String>.turned(id: String): List<String> = if (id in this) this - id else this + id

/** Offers the accounts [ids] to somebody, or takes them back once every one is offered. */
fun Books.turnFor(ids: List<String>, person: String): List<JsonObject> {
    val meant = data.accounts.filter { it.id in ids }
    val all = meant.all { person in it.given }
    return meant.filter { (person in it.given) == all }.map { command("share", "account" to it.id, "with" to it.given.turned(person)) }
}

/** Says who shares an account with me. My own needs no words. */
fun Books.heldBy(a: Account): String? = others.find { it.id == a.holder }?.let { if (it.name.isEmpty()) t("Shared with you") else t("Shared by {person}", "person" to it.name) }
