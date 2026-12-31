package cashcalibur.halleluja.design.data

import androidx.compose.runtime.getValue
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
import kotlinx.serialization.json.decodeFromJsonElement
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

    internal fun forget() = question?.cancel()

    private companion object {
        const val STEP = 500L
        const val OPENING = 240
        const val LONG = 90

        /** Says a long pause in minutes. */
        fun pause(e: Refused): Refused =
            if (e.retryAfter < LONG) Refused("throttled", retryAfter = max(2, e.retryAfter)) else Refused("throttledLong", retryAfter = ceil(e.retryAfter / 60.0).toInt())
    }
}
