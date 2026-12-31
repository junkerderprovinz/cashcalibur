package cashcalibur.halleluja.design.data

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.logic.BankLooks
import cashcalibur.halleluja.design.logic.Catalog
import cashcalibur.halleluja.design.logic.Message
import cashcalibur.halleluja.design.net.Cookies
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.Server
import cashcalibur.halleluja.design.net.Shelf
import cashcalibur.halleluja.design.net.Untrusted
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.words.Language
import cashcalibur.halleluja.design.words.Words
import kotlin.properties.ReadWriteProperty
import kotlin.reflect.KProperty
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.job
import kotlinx.coroutines.launch
import kotlinx.coroutines.plus
import kotlinx.serialization.SerializationException
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.decodeFromJsonElement
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

/**
 * The app on this phone: which server it talks to and how it looks here. [tables] reads one of the word tables by its
 * file name, [clear] takes the messages off the screen, and [spoken] names the language of the phone.
 */
class Phone(
    private val keep: Keep,
    private val shelf: Shelf,
    private val scope: CoroutineScope,
    private val tables: (String) -> String,
    private val clear: () -> Unit,
    private val spoken: () -> String,
) {
    /** A setting of this phone, which is written down with every change. */
    private fun <T> kept(key: String, read: (String?) -> T, write: (T) -> String?) = object : ReadWriteProperty<Any?, T> {
        private var now by mutableStateOf(read(keep[key]))
        override fun getValue(thisRef: Any?, property: KProperty<*>) = now
        override fun setValue(thisRef: Any?, property: KProperty<*>, value: T) {
            now = value
            keep[key] = write(value)
        }
    }

    var look: Look by kept("look", ::lookFrom) { WIRE.encodeToString(it) }

    /** Whether the app asks for the screen lock of the phone. */
    var lock: Boolean by kept("lock", { it == "true" }, Boolean::toString)
    val cover = AppLock()

    /** Whether somebody wants to hear what happens to the money while the app is closed. */
    var hears: Boolean by kept("hears", { it == "true" }, Boolean::toString)

    /** The picture the overview starts with. */
    var head: Head by kept("head", { id -> Head.entries.find { it.id == id } ?: Head.Road }, Head::id)

    private var picked: Language? by kept("language", { code -> code?.let { Language.of(it) } }) { it?.code }

    /** The language somebody picked, or null for that of the phone. */
    var language: Language?
        get() = picked
        set(value) {
            picked = value
            speak()
        }

    /** Goes up with every change of the language, since the words are read where they are drawn. */
    var turn by mutableIntStateOf(0)
        private set

    /** What there is at the server, or null until somebody has named one. */
    var session: Session? by mutableStateOf(null)
        private set
    private var life: CoroutineScope? = null
    private var visible = false

    /** The pictures and the categories to start with. */
    val catalog by lazy { Catalog(tables("catalog.json")) }
    val looks by lazy { BankLooks(tables("looks.json"), catalog) }

    init {
        speak()
        keep["address"]?.toHttpUrlOrNull()?.let { begin(it, keep["pin"]) }
    }

    /** Takes the words of the chosen language, or of the phone where that has changed. */
    fun speak() {
        val next = language ?: Language.of(spoken())
        if (turn > 0 && next == Words.language) return
        Words.speak(next, tables)
        turn++
    }

    /** Goes to the server at [address], whose own certificate has the fingerprint [pin]. */
    fun join(address: HttpUrl, pin: String? = null) {
        if (keep["address"] != address.toString()) {
            shelf.write(null)
            clear()
            keep[GLANCE] = null
            keep[TOLD] = null
            keep[Consent.LEFT] = null
        }
        end()
        keep["address"] = address.toString()
        keep["pin"] = pin
        begin(address, pin)
    }

    private fun begin(address: HttpUrl, pin: String?) {
        val mine = scope + SupervisorJob(scope.coroutineContext.job)
        life = mine
        session = Session(Server(address, Cookies(address, shelf), pin) { Words.language.locale.toLanguageTag() }, keep, mine, clear = clear).also { if (visible) it.front() }
    }

    private fun end() {
        session?.end()
        life?.cancel()
        session = null
    }

    /** Leaves the server and signs out there if it can still be reached. */
    fun part() {
        val server = session?.server ?: return
        end()
        clear()
        for (key in listOf("address", "pin", "leaving", GLANCE, TOLD, Consent.LEFT)) keep[key] = null
        server.detach()
        scope.launch {
            try {
                server.ask("POST", "signin/v1/logout")
            } catch (e: Refused) {
                // The server ends an unused session by itself.
            } catch (e: Untrusted) {
                // The same.
            }
        }
    }

    /** What happened to the money and was not shown on this phone yet. A server out of reach is asked again later. */
    suspend fun messages(): List<Message> {
        val session = session ?: return emptyList()
        val list = try {
            session.partAtLast()
            WIRE.decodeFromJsonElement<List<Message>>(session.server.ask("GET", "news"))
        } catch (e: Refused) {
            return emptyList()
        } catch (e: Untrusted) {
            return emptyList()
        }
        val told = keep[TOLD]?.lines().orEmpty()
        val new = list.filter { it.tag !in told }
        if (new.isNotEmpty()) keep[TOLD] = (told + new.map(Message::tag)).takeLast(REMEMBER).joinToString("\n")
        return new
    }

    fun front() {
        visible = true
        session?.front()
    }

    fun back() {
        visible = false
        session?.back()
    }

    private companion object {
        const val REMEMBER = 500
    }
}

private fun lookFrom(kept: String?): Look = try {
    kept?.let { WIRE.decodeFromString<Look>(it) } ?: Look()
} catch (e: SerializationException) {
    Look()
}
