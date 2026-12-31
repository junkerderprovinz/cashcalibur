package cashcalibur.halleluja.design.data

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.jsonOf
import kotlin.math.ceil
import kotlin.math.max
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.delay
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** What the sign-in offers before anybody is signed in. */
@Serializable
data class SignInOptions(val open: Boolean = false, val minPassword: Int = 8, val signedIn: Boolean = false, val passkeys: Boolean = false)

/** What a new password has cost. */
@Serializable
data class Removed(val passkeys: Int = 0, val twoFactor: Boolean = false)

@Serializable
data class SignedIn(
    val name: String? = null,
    val owner: Boolean = false,
    val password: Boolean = false,
    val twoFactor: Boolean = false,
    val recoveryLeft: Int = 0,
    val fresh: Boolean = true,
    val askPassword: Boolean = false,
)

/** The question for the password before a sensitive change. With [code] it wants one of the second factor as well. */
class Question(val code: Boolean) {
    internal val answer = CompletableDeferred<Boolean>()
    fun cancel() {
        answer.complete(false)
    }
}

/** Signs in and out, and asks for the password again where the server wants it. */
class Access(private val session: Session) {
    var question: Question? by mutableStateOf(null)
        private set

    suspend fun ask(method: String, path: String, vararg fields: Pair<String, Any?>): JsonElement = try {
        session.server.ask(method, "signin/v1/$path", if (method == "GET") null else jsonOf(fields.toMap()) as JsonObject)
    } catch (e: Refused) {
        if (e.code == Refused.SIGN_IN_FIRST || e.code == "setPasswordFirst") session.ended(e.code)
        throw if (e.code == "throttled") pause(e) else e
    }

    suspend fun options(): SignInOptions = WIRE.decodeFromJsonElement(ask("GET", "options"))
    suspend fun me(): SignedIn = WIRE.decodeFromJsonElement(ask("GET", "me"))

    /** Tells whether a code of the second factor is still missing. */
    suspend fun signIn(password: String): Boolean {
        val said = ask("POST", "login", "password" to password).jsonObject
        if (said["step"]?.jsonPrimitive?.content == "code") return true
        session.enter()
        return false
    }

    suspend fun signInWithCode(code: String) {
        ask("POST", "login/totp", "code" to code.trim())
        session.enter()
    }

    /** Has the server write a code to its log with which the password can be reset. */
    suspend fun askForReset() {
        ask("POST", "reset-code")
    }

    suspend fun reset(code: String, password: String): Removed = WIRE.decodeFromJsonElement(ask("POST", "reset", "code" to code.trim(), "password" to password))

    /** Opens the data of a server that was moved, and waits until the app has taken over there. */
    suspend fun unlock(secret: String) {
        session.server.ask("POST", "start-secret", jsonOf(mapOf("secret" to secret)) as JsonObject)
        repeat(OPENING) {
            session.sync()
            if (session.stage != Stage.Moved) return
            delay(STEP)
        }
        throw Refused(Refused.OFFLINE)
    }

    /** Runs a request that needs a fresh sign-in, and once more after the question for the password. Null when somebody closes it. */
    suspend fun <T> confirmed(run: suspend () -> T): T? {
        try {
            return run()
        } catch (e: Refused) {
            if (!e.askPassword) throw e
        }
        val me = me()
        return if (me.fresh || answered(Question(me.twoFactor))) run() else null
    }

    private suspend fun answered(asked: Question): Boolean {
        question?.cancel()
        question = asked
        try {
            return asked.answer.await()
        } finally {
            if (question === asked) question = null
        }
    }

    suspend fun answer(asked: Question, password: String, code: String) {
        ask("POST", "me/confirm", *listOfNotNull("password" to password, if (asked.code) "code" to code.trim() else null).toTypedArray())
        asked.answer.complete(true)
    }

    internal fun forget() {
        question?.cancel()
        changed = null
    }

    /** Goes up when the sign-in was changed here, since what a page has read about it is then out of date. */
    var changes by mutableIntStateOf(0)
        private set

    /** The password the owner has just changed, until the window that offers a new key is done with it. */
    var changed: Changed? = null
        private set

    private suspend fun moved() {
        changes++
        session.sync()
    }

    suspend fun facts(): LockFacts {
        val options = options()
        val me = me()
        return LockFacts(
            me,
            options.minPassword,
            if (me.password) listed(ask("GET", "me/sessions"), "sessions") else emptyList(),
            if (me.password) listed(ask("GET", "me/passkeys"), "passkeys") else emptyList(),
            if (session.books.data.person.owner) encryption() else null,
        )
    }

    private inline fun <reified T> listed(said: JsonElement, name: String): List<T> = WIRE.decodeFromJsonElement(said.jsonObject.getValue(name))

    /** Sets the password, or changes the [current] one. Tells whether it is a short one, or nothing when somebody closes the question. */
    suspend fun setPassword(next: String, current: String?): Boolean? {
        val said = confirmed { ask("PUT", "me/password", *listOfNotNull(current?.let { "current" to it }, "next" to next).toTypedArray()) } ?: return null
        changed = if (current != null && session.books.data.person.owner) Changed(next, current) else null
        moved()
        return said.jsonObject["short"]?.jsonPrimitive?.booleanOrNull == true
    }

    /** Tells whether it is gone. It stays when somebody closes the question. */
    suspend fun removePassword(current: String): Boolean = (confirmed { ask("DELETE", "me/password", "current" to current) } != null).also { if (it) moved() }

    /** Lets the password stand in for a fresh sign-in, or no longer. Tells whether it went through. */
    suspend fun askForPassword(on: Boolean): Boolean = (confirmed { ask("PATCH", "settings", "askPassword" to on) } != null).also { changes++ }

    suspend fun endSession(id: String) {
        ask("DELETE", "me/sessions/$id")
        moved()
    }

    suspend fun endOtherSessions() {
        ask("DELETE", "me/sessions")
        moved()
    }

    suspend fun startFactor(): FactorKey? = confirmed { WIRE.decodeFromJsonElement<FactorKey>(ask("POST", "me/totp")) }

    /** Turns the second factor on. The recovery codes are missing where the owner still has some. */
    suspend fun turnFactorOn(code: String): List<String> = codesIn(ask("POST", "me/totp/confirm", "code" to code.trim())).also { moved() }

    suspend fun turnFactorOff(code: String) {
        ask("DELETE", "me/totp", "code" to code.trim())
        moved()
    }

    suspend fun newFactorCodes(): List<String>? = confirmed { codesIn(ask("POST", "me/totp/codes")) }?.also { moved() }

    private fun codesIn(said: JsonElement): List<String> = said.jsonObject["codes"]?.jsonArray.orEmpty().map { it.jsonPrimitive.content }

    /** Offers new recovery codes after a new password, since whoever knew the old one may have them too. */
    suspend fun offerCodes() {
        if (changed == null) return
        val now = encryption()
        if (now.sealed) session.open(Sheet.Codes(had = now.codes > 0, renewable = true)) else changed = null
    }

    suspend fun encryption(): Encryption = WIRE.decodeFromJsonElement(session.server.ask("GET", "encryption"))

    /** Makes the recovery codes that open the data. The ones from before no longer work. */
    suspend fun newKeyCodes(): List<String>? = confirmed { codesIn(session.server.ask("POST", "encryption/codes", JsonObject(emptyMap()))) }?.also { moved() }

    /**
     * Has the server encrypt everything with a new key and waits while it is closed. Tells whether there is a new key by
     * the end, or nothing when somebody closes the question.
     */
    suspend fun renew(known: Changed): Boolean? {
        val before = encryption().renewed
        confirmed { session.server.ask("POST", "encryption/renew", jsonOf(mapOf("password" to known.password, "old" to known.old)) as JsonObject) } ?: return null
        session.close()
        session.sync()
        while (session.stage == Stage.Renewing) {
            delay(STEP)
            session.sync()
        }
        changes++
        return session.stage == Stage.Ready && encryption().renewed != before
    }

    fun forgetChanged() {
        changed = null
    }

    private companion object {
        const val STEP = 500L
        const val OPENING = 240
        const val LONG = 90

        /** Says a long pause in minutes. */
        fun pause(e: Refused): Refused =
            if (e.retryAfter < LONG) Refused("throttled", retryAfter = max(2, e.retryAfter)) else Refused("throttledLong", retryAfter = ceil(e.retryAfter / 60.0).toInt())
    }
}
