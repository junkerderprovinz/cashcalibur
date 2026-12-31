package cashcalibur.halleluja.design.data

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.net.refusalOf
import kotlinx.coroutines.delay
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.decodeFromJsonElement

/** A bank that speaks FinTS. Without an [address] the person has to know it. */
@Serializable
data class FinTsBank(val code: String, val name: String, val city: String = "", val address: Boolean = false)

/** Whether this server is registered for FinTS, and the banks a search has found. */
@Serializable
data class FinTsBanks(val product: Boolean = false, val banks: List<FinTsBank> = emptyList())

@Serializable
data class Method(val id: String, val name: String)

@Serializable
enum class BankStep {
    @SerialName("working") Working,
    @SerialName("method") Method,
    @SerialName("device") Device,
    @SerialName("confirm") Confirm,
    @SerialName("tan") Tan,
    @SerialName("done") Done,
}

/**
 * What the bank wants next while somebody signs in. [nr] ties an answer to its question. With a [button] the bank
 * wants to hear when something was approved, and [wrong] says that it did not take the last TAN.
 */
@Serializable
data class BankQuestion(
    val id: String,
    val nr: Int,
    val step: BankStep = BankStep.Working,
    val methods: List<Method> = emptyList(),
    val devices: List<String> = emptyList(),
    val text: String = "",
    val button: Boolean = false,
    val picture: String? = null,
    val flicker: String? = null,
    val wrong: Boolean = false,
    val name: String = "",
) {
    /** These go on by themselves, so there is only something to wait for. */
    val waits: Boolean get() = step == BankStep.Working || (step == BankStep.Confirm && !button)
}

/** Signs in at a [bank] that is new here. The [address] is only sent where the bank is not known by one. */
fun signInAt(bank: FinTsBank, login: String, pin: String, address: String): JsonObject {
    val fields = mapOf("bank" to bank.code, "login" to login.trim(), "pin" to pin)
    return jsonOf(mapOf("name" to bank.name, "fields" to if (bank.address) fields else fields + ("address" to address.trim()))) as JsonObject
}

/** Signs in again at the bank that is here as [name], with its old PIN where none is typed. */
fun signInAgain(name: String, pin: String): JsonObject =
    jsonOf(mapOf("again" to name, "fields" to if (pin.isEmpty()) emptyMap() else mapOf("pin" to pin))) as JsonObject

/** Signs in at a bank by FinTS and follows it step by step. [failed] hears the code of what went wrong. */
class FinTsSignIn(private val session: Session, private val done: (String) -> Unit, private val failed: (String) -> Unit) {
    var question: BankQuestion? by mutableStateOf(null)
        private set
    private var open: String? = null

    /** Goes up with every stop, so an answer that comes later is known to be for nobody. */
    private var run = 0

    fun stop() {
        run++
        open?.let(::end)
        open = null
        question = null
    }

    suspend fun start(body: JsonObject) = follow(null) { read("fints", body) }

    suspend fun answer(text: String) {
        val q = question ?: return
        question = BankQuestion(q.id, q.nr)
        follow(q.id) { next(q, text) }
    }

    // The server refuses this when the sign-in has already ended by itself.
    private fun end(id: String) {
        session.run { refusalOf { session.server.ask("DELETE", "fints/$id") } }
    }

    private suspend fun read(path: String, body: JsonObject): BankQuestion = WIRE.decodeFromJsonElement(session.send(path, body))

    /** Asks again after a break in the connection, which a phone has while the app of the bank is in front. */
    private suspend fun next(q: BankQuestion, answer: String? = null): BankQuestion {
        val body = jsonOf(listOfNotNull("nr" to q.nr, answer?.let { "answer" to it }).toMap()) as JsonObject
        while (true) {
            try {
                return read("fints/${q.id}", body)
            } catch (e: Refused) {
                if (e.code != Refused.OFFLINE || open != q.id) throw e
                delay(PAUSE)
            }
        }
    }

    private suspend fun follow(id: String?, coming: suspend () -> BankQuestion) {
        val mine = run
        val why = refusalOf {
            var q = coming()
            if (mine != run) {
                if (id == null) end(q.id)
                return
            }
            open = q.id
            question = q
            while (q.waits) {
                q = next(q)
                if (mine != run) return
                if (q.nr != question?.nr) question = q
            }
            if (q.step == BankStep.Done) {
                open = null
                done(q.name)
            }
        }
        if (why == null || mine != run) return
        open = null
        question = null
        failed(why)
    }

    private companion object {
        const val PAUSE = 2000L
    }
}
