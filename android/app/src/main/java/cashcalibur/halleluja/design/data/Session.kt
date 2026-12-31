package cashcalibur.halleluja.design.data

import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.logic.Books
import cashcalibur.halleluja.design.logic.Filter
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.WHOLE
import cashcalibur.halleluja.design.net.Done
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.Server
import cashcalibur.halleluja.design.net.Untrusted
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.words.sentence
import cashcalibur.halleluja.design.words.t
import java.time.Duration
import java.time.LocalDate
import java.time.LocalDateTime
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.DeserializationStrategy
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.serializer
import okhttp3.sse.EventSource

/** What there is to show: nothing yet, the sign-in, a server that cannot open its data or seals it with a new key, one out of reach or under a strange name or certificate, or the app. */
enum class Stage { Loading, Locked, Moved, Renewing, Offline, Stranger, Untrusted, Ready }

private val NOTHING get() = Books(Reply(rev = 0, today = LocalDate.now().toString(), person = Me()))

/** The app at one server: what it knows and how it is changed. It is only touched on the main thread. */
class Session(val server: Server, private val keep: Keep, private val scope: CoroutineScope, private val work: CoroutineContext = Dispatchers.Default, private val clear: () -> Unit = {}) {
    var stage by mutableStateOf(Stage.Loading)
        private set

    /** The certificate of the server where Android does not trust it. */
    var fingerprint: String? by mutableStateOf(null)
        private set
    var books: Books by mutableStateOf(NOTHING)
        private set
    var view by mutableStateOf(View())
        private set
    val toasts = Toasts(scope)
    val access = Access(this)
    val consent = Consent(this, keep)

    /** Arrangements on their way to the server. They stay on top of what it sends meanwhile, so a quick second tap never builds on an older one. */
    private val ahead = mutableStateListOf<JsonObject>()
    val prefs: Prefs by derivedStateOf {
        val known = books.data.prefs
        if (ahead.isEmpty()) known else WIRE.decodeFromJsonElement(JsonObject(ahead.fold(WIRE.encodeToJsonElement(known).jsonObject.toMap()) { all, patch -> all + patch }))
    }

    private var rev = 0L

    /** Counts how often the app has started over. What was asked for before that is about data it has let go of. */
    private var era = 0
    private val taking = Mutex()
    private var asking: Deferred<Unit>? = null

    /** The newest revision that was told of while a request was under way, whose answer may be older. */
    private var told = 0L

    /** When the server last answered. */
    private var heard = 0L

    /** What takes back the change that was answered last, where the server can. */
    private var lastUndo: String? = null

    private val signedIn get() = books.data.person.id.isNotEmpty()

    private suspend fun <T> read(said: JsonElement, how: DeserializationStrategy<T>): T = withContext(work) { WIRE.decodeFromJsonElement(how, said) }

    private suspend fun take(reply: Reply, from: Int) {
        val somebodyElse = taking.withLock {
            // An answer that was overtaken by a newer one knows less than the app does.
            if (from != era || !reply.full && reply.rev < rev) return
            val was = books
            if (signedIn && reply.person.id != was.data.person.id) return@withLock true
            val now = withContext(work) { Books(reply.over(was.data)) }
            if (from != era) return
            rev = reply.rev
            Now.today = reply.today
            Now.currency = reply.currency
            view.listing = view.listing.copy(filter = followed(view.listing.filter, was, now))
            books = now
            stage = Stage.Ready
            false
        }
        if (somebodyElse) {
            leave()
            sync()
        } else if (inFront && news == null) {
            listen()
        }
    }

    /** Fetches what changed. Several calls at once share one request. */
    suspend fun sync() {
        (asking ?: begin()).await()
    }

    private fun begin(): Deferred<Unit> {
        val from = era
        lateinit var mine: Deferred<Unit>
        mine = scope.async(start = CoroutineStart.LAZY) {
            try {
                catchUp(from)
            } catch (e: Refused) {
                if (from == era) follow(e)
            } catch (e: Untrusted) {
                fingerprint = e.fingerprint
                stage = Stage.Untrusted
            } finally {
                if (asking === mine) asking = null
            }
        }
        asking = mine
        return mine
    }

    private fun follow(e: Refused) {
        when (e.code) {
            Refused.SIGNED_OUT -> stage = Stage.Locked
            "start_locked" -> stage = Stage.Moved
            "renewing" -> stage = Stage.Renewing
            "host_unknown" -> stage = Stage.Stranger
            else -> if (stage == Stage.Loading) stage = Stage.Offline
        }
    }

    /** Tells the server of a sign-out it has not heard of yet. */
    internal suspend fun partAtLast() {
        if (keep[LEAVING] == null) return
        server.ask("POST", "signin/v1/logout")
        keep[LEAVING] = null
    }

    private suspend fun catchUp(from: Int) {
        partAtLast()
        do {
            told = 0
            val reply = read(server.ask("GET", "state?since=$rev"), serializer<Reply>())
            heard = System.currentTimeMillis()
            take(reply, from)
        } while (from == era && told > rev)
    }

    /** Sends something that changes data to an endpoint of its own and takes over what comes back. */
    suspend fun send(path: String, body: JsonObject = JsonObject(emptyMap()), method: String = "POST"): JsonElement {
        val since = rev
        return changed { server.ask(method, path, body, since) }
    }

    /** The same for a request that brings its body along, such as a file. */
    suspend fun changed(run: suspend () -> JsonElement): JsonElement {
        // A window that closes with a change of person still wants to save what was typed there, and that is nothing for the next one.
        if (!signedIn) throw Refused(Refused.SIGNED_OUT)
        val from = era
        try {
            val done = read(run(), serializer<Done>())
            take(done.state, from)
            lastUndo = done.undo
            return done.result
        } catch (e: Refused) {
            if (e.code == Refused.SIGNED_OUT && from == era) stage = Stage.Locked
            throw e
        }
    }

    /** The revision that is known here, for a request that names it in its address. */
    val since: Long get() = rev

    suspend fun act(command: JsonObject): JsonElement = send("do", buildJsonObject { put("command", command) })
    suspend fun actAll(commands: List<JsonObject>): JsonElement = act(command("all", "commands" to commands))

    /** Runs something that can be refused. The reason goes to the person in the [words] for it, if there are any, and the answer is then missing. */
    suspend fun <T> attempt(words: (Refused) -> String? = ::sentence, run: suspend () -> T): T? = try {
        run()
    } catch (e: Refused) {
        // Nobody is left to read it after a sign-out.
        if (signedIn) words(e)?.let(::say)
        null
    } catch (e: Untrusted) {
        say(sentence(Refused.OFFLINE))
        null
    }

    /** A command whose refusal is told by itself. Tells whether it went through. */
    suspend fun tell(command: JsonObject): Boolean = attempt { act(command) } != null

    /** The same for one that can ask for the password first. */
    suspend fun tellConfirmed(command: JsonObject): Boolean = attempt { access.confirmed { act(command) } } != null

    private val turns = Mutex()

    /** Runs a change that sends a whole thing back after the ones before it, so that none is written over with an older state. */
    suspend fun <T> inTurn(run: suspend () -> T): T = turns.withLock { run() }

    /** Changes a contract as it is when its turn has come. Tells whether it went through. */
    suspend fun patchContract(id: String, patch: (Contract) -> Contract): Boolean = inTurn {
        val c = books.data.contracts.find { it.id == id } ?: return@inTurn false
        tell(command("putContract", "was" to c.name, "contract" to WIRE.encodeToJsonElement(patch(c))))
    }

    /** Shows an arrangement at once and takes it back when the server refuses it. */
    suspend fun prefer(patch: JsonObject): Boolean {
        ahead += patch
        try {
            return inTurn { tell(command("prefs", "patch" to patch)) }
        } finally {
            ahead -= patch
        }
    }

    fun say(text: String) = toasts.show(text)

    /** Says what has just been changed, with a button that takes it back. */
    fun sayDone(text: String) = toasts.show(text, lastUndo)

    fun takeBack() {
        val id = toasts.said?.undo ?: return
        toasts.hide()
        run { if (tell(command("undo", "id" to id))) say(t("Everything is back the way it was.")) }
    }

    /** Runs what a tap sets off. It goes on after its window has closed. */
    fun run(what: suspend () -> Unit): Job = scope.launch { what() }

    fun open(sheet: Sheet) {
        view.sheet = sheet
    }

    fun close() {
        view.sheet = null
    }

    /** Whether the figures are covered, which every start of the app remembers. */
    var hide: Boolean
        get() = Now.hide
        set(value) {
            Now.hide = value
            keep["hide"] = value.toString()
        }

    init {
        Now.hide = keep["hide"] == "true"
    }

    /** Lets go of every answer still under way, so that the next one comes whole. */
    private fun forget() {
        era++
        asking = null
        ahead.clear()
        rev = 0
    }

    /** Leaves nothing of a person behind for whoever comes next. */
    private fun leave() {
        forget()
        deafen()
        access.forget()
        consent.forget()
        toasts.hide()
        clear()
        keep[GLANCE] = null
        keep[TOLD] = null
        books = NOTHING
        view = View()
        stage = Stage.Loading
    }

    /** Signs this phone out. A server out of reach hears of it before anything else is asked. Tells whether it knows by the end. */
    suspend fun signOut(): Boolean {
        keep[LEAVING] = "true"
        leave()
        sync()
        return keep[LEAVING] == null
    }

    /** Starts anew after somebody has signed in. */
    suspend fun enter() {
        keep[LEAVING] = null
        forget()
        sync()
    }

    /** The server ended the session, or the password was removed on another device while this one asked for it. */
    internal fun ended(code: String) {
        if (code == Refused.SIGN_IN_FIRST) {
            stage = Stage.Locked
        } else if (stage == Stage.Locked) {
            forget()
            run { sync() }
        }
    }

    private var inFront = false
    private var news: EventSource? = null
    private var again: Job? = null
    private var rest: Job? = null
    private var watch: Job? = null
    private var broken = false

    /** Somebody looks at the app: hears about changes from other devices and catches up. */
    fun front() {
        inFront = true
        rest?.cancel()
        watch?.cancel()
        if (stage == Stage.Ready && news == null) listen()
        val since = System.currentTimeMillis()
        watch = scope.launch {
            launch { sync() }
            launch { turnDays() }
            launch {
                while (true) {
                    delay(AGAIN)
                    if (stage in WAITING) sync()
                }
            }
            delay(PATIENCE)
            if (stage == Stage.Ready && heard < since) say(sentence(Refused.OFFLINE))
        }
    }

    fun back() {
        inFront = false
        watch?.cancel()
        rest = scope.launch {
            delay(REST)
            deafen()
        }
    }

    /** The server only tells of changes, and midnight is none. */
    private suspend fun turnDays() {
        var wait = toMidnight()
        while (true) {
            delay(wait)
            val day = Now.today
            sync()
            wait = if (Now.today == day) LATER else toMidnight()
        }
    }

    private fun listen() {
        lateinit var mine: EventSource
        fun here(what: () -> Unit) = scope.launch { if (news === mine) what() }
        mine = server.listen(
            opened = {
                here {
                    run { sync() }
                    broken = false
                }
            },
            told = { said ->
                here {
                    // Zero stands for changes that were missed.
                    val newest = if (said == 0L) Long.MAX_VALUE else said
                    if (newest > rev) if (asking != null) told = maxOf(told, newest) else run { sync() }
                }
            },
            ended = {
                here {
                    broken = true
                    news = null
                    // The news end with the session, and only asking tells that apart from a break.
                    run { sync() }
                    again = run {
                        delay(AGAIN)
                        if (inFront && stage == Stage.Ready && news == null) listen()
                    }
                }
            },
        )
        news = mine
    }

    /** The phone goes to another server. */
    fun end() {
        inFront = false
        deafen()
    }

    private fun deafen() {
        again?.cancel()
        news?.cancel()
        news = null
    }

    private companion object {
        /** Written down, so that it also holds after the app was closed. */
        const val LEAVING = "leaving"

        /** How long to wait before a server that was out of reach is asked again. */
        const val AGAIN = 5000L

        /** How long an app that nobody looks at still listens. */
        const val REST = 10_000L

        /** How long a phone may take to find its network again before the server counts as out of reach. */
        const val PATIENCE = 8000L

        /** How long to wait where the server still has the old day after midnight. */
        const val LATER = 10 * 60_000L
        val WAITING = setOf(Stage.Offline, Stage.Moved, Stage.Renewing)

        fun toMidnight(): Long = Duration.between(LocalDateTime.now(), LocalDate.now().plusDays(1).atTime(0, 0, 5)).toMillis()
    }
}

/** Another device may have renamed or deleted the category the bookings are filtered by. */
private fun followed(filter: Filter, was: Books, now: Books): Filter {
    val old = was.category(filter.category) ?: return filter
    val new = now.data.categories.find { it.id == old.id }
    return filter.copy(category = new?.name, sub = filter.sub?.takeIf { sub -> new != null && (sub == WHOLE || new.subs.any { it.name == sub }) })
}
