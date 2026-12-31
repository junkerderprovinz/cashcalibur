package cashcalibur.halleluja.design.data

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.net.refusalOf
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.decodeFromJsonElement

/** How it went at the bank. [known] is the number of the newest account from before, where the bank brings one that is new. */
@Serializable
data class CameBack(val bank: String? = null, val known: String? = null, val trouble: String? = null)

/**
 * The way to a bank that asks on a page of its own, and back. The bank sends its answer to the server through the
 * browser, so the app only learns of it there and asks for the code that page shows.
 */
class Consent(private val session: Session, private val keep: Keep) {
    /** Whether this phone has sent somebody to a bank. It is written down, since the app may be closed meanwhile. */
    private var waiting by mutableStateOf(keep[LEFT] != null)

    /** The bank whose answer is being used. The news that nothing waits there any more can be here before the reply. */
    private var held: String? by mutableStateOf(null)

    /** The bank that waits for its code, empty where its name is not known, or null while there is none. */
    val bank: String? get() = held ?: session.books.data.consent?.takeIf { waiting }

    var cameBack: CameBack? by mutableStateOf(null)
        private set

    private var told: CameBack? = null

    /** How it went, the first time somebody asks. */
    fun news(): CameBack? = cameBack?.takeIf { it !== told }?.also { told = it }

    fun leaving() {
        keep[LEFT] = "true"
        waiting = true
    }

    fun drop() {
        keep[LEFT] = null
        waiting = false
    }

    /** Has the server take the consent. Returns the reason where another try can work. */
    suspend fun confirm(code: String): String? {
        held = bank
        try {
            val why = refusalOf {
                val back = WIRE.decodeFromJsonElement<CameBack>(session.server.ask("POST", "enable/confirm", jsonOf(mapOf("code" to code)) as JsonObject))
                session.sync()
                cameBack = back
            }
            if (why in AGAIN) return why
            if (why != null) cameBack = CameBack(trouble = why)
            drop()
            return null
        } finally {
            held = null
        }
    }

    internal fun forget() {
        drop()
        cameBack = null
    }

    companion object {
        internal const val LEFT = "to-bank"
        private val AGAIN = setOf("confirmation_wrong", Refused.OFFLINE, Refused.SIGNED_OUT)
    }
}
