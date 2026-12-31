package cashcalibur.halleluja.design.data

import cashcalibur.halleluja.design.logic.Answer
import cashcalibur.halleluja.design.logic.Draft
import cashcalibur.halleluja.design.logic.Turn
import cashcalibur.halleluja.design.logic.asking
import cashcalibur.halleluja.design.logic.review
import cashcalibur.halleluja.design.logic.told
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.Untrusted
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.words.sentence
import cashcalibur.halleluja.design.words.t
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** Asks the assistant and puts what it says into words. */
suspend fun Session.hear(path: String, body: JsonObject): Answer = books.told(WIRE.decodeFromJsonElement(server.ask("POST", "ki/$path", body)))

/** Asks a [question] and keeps it with its answer. What went wrong is an answer too, so nobody waits for one. */
suspend fun Session.ask(question: String) {
    // Whoever has signed out meanwhile has let go of this view, and the next person gets another.
    val view = view
    val before = view.talk
    view.talk = before + Turn(question)
    val answer = try {
        hear("ask", asking(question, before))
    } catch (e: Refused) {
        Answer(sentence(e), from = t("I didn't work anything out for this"))
    } catch (e: Untrusted) {
        Answer(sentence(Refused.OFFLINE), from = t("I didn't work anything out for this"))
    }
    view.talk = view.talk.dropLast(1) + Turn(question, answer)
}

/** Enters the booking of an answer and remembers what came of it. */
suspend fun Session.enter(turn: Turn, entry: Draft) {
    val view = view
    val id = attempt {
        act(command("addBooking", "name" to entry.name, "amount" to entry.amount, "category" to (entry.category ?: JsonNull), "sub" to entry.sub, "account" to entry.account, "day" to entry.day))
    } ?: return
    view.talk = view.talk.map { if (it === turn) it.copy(done = id.jsonPrimitive.content) else it }
}

/** What there is to say about a month. */
suspend fun Session.explain(month: String): Answer = try {
    hear("review", jsonOf(mapOf("month" to month)).jsonObject)
} catch (e: Refused) {
    books.review(month)
} catch (e: Untrusted) {
    books.review(month)
}
