package cashcalibur.halleluja.design.net

import cashcalibur.halleluja.design.data.Reply
import java.io.File
import java.io.IOException
import java.security.SecureRandom
import java.security.cert.X509Certificate
import java.time.Duration
import java.util.concurrent.TimeUnit
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLException
import javax.net.ssl.SSLSession
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import okhttp3.Call
import okhttp3.Callback
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.sse.EventSource
import okhttp3.sse.EventSourceListener
import okhttp3.sse.EventSources
import okio.ByteString
import okio.ByteString.Companion.encodeUtf8
import okio.sink

/** Reads what the server says, also what a newer one says beside it. It leaves out what is null and writes everything else, since the server does not know which values the app takes for granted. */
val WIRE = Json {
    ignoreUnknownKeys = true
    explicitNulls = false
    encodeDefaults = true
    coerceInputValues = true
}

/** What a change came to. [undo] takes it back, where the server can. */
@Serializable
data class Done(val result: JsonElement = JsonNull, val undo: String? = null, val state: Reply)

@Serializable
private class Refusal(val error: String? = null, val askPassword: Boolean = false, val askCode: Boolean = false, val retryAfter: Int = 0)

/** Turns what somebody typed into the address of a server. Without a scheme it is https, or http for an address in the home network. */
fun addressFrom(typed: String): HttpUrl? {
    val text = typed.trim()
    if (text.isEmpty() || text.any(Char::isWhitespace)) return null
    if ("://" in text) return text.toHttpUrlOrNull()?.resolve("/")
    val https = "https://$text".toHttpUrlOrNull()?.resolve("/") ?: return null
    return if (isAtHome(https.host)) "http://$text".toHttpUrlOrNull()?.resolve("/") else https
}

/** Loopback, private and link-local addresses, and those a private network such as Tailscale hands out. */
private val PRIVATE = Regex("""(0|10|127)\..*|192\.168\..*|169\.254\..*|172\.(1[6-9]|2\d|3[01])\..*|100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\..*""")
private val PRIVATE_V6 = Regex("""::1|f[cd].*|fe[89ab].*""")

/** Endings that only mean something in the network around the server, the same ones it knows itself. */
private val INSIDE = Regex(""".+\.(local|localhost|internal|lan|home|arpa|fritz\.box)""")

/** Whether a [host] is only found in the own network. */
fun isAtHome(host: String): Boolean = when {
    host.first().isDigit() && host.all { it.isDigit() || it == '.' } -> PRIVATE.matches(host)
    ':' in host -> PRIVATE_V6.matches(host)
    else -> '.' !in host || INSIDE.matches(host)
}

/** One CashCalibur server, spoken to the way its own page does. */
class Server(val address: HttpUrl, private val cookies: Cookies, pin: String?, waits: Duration = Duration.ofSeconds(90), private val language: () -> String) {
    private val trust = PinnedTrust(pin)
    val http: OkHttpClient = OkHttpClient.Builder()
        .cookieJar(cookies)
        .sslSocketFactory(SSLContext.getInstance("TLS").apply { init(null, arrayOf(trust), null) }.socketFactory, trust)
        .apply { if (pin != null) hostnameVerifier { host, session -> trusted(pin, session) || HttpsURLConnection.getDefaultHostnameVerifier().verify(host, session) } }
        .connectTimeout(8, TimeUnit.SECONDS)
        .readTimeout(waits)
        .writeTimeout(90, TimeUnit.SECONDS)
        .addInterceptor { chain -> chain.proceed(chain.request().newBuilder().header("Accept-Language", language()).build()) }
        .build()

    /** Waits for what the server works on for minutes without a word, such as a large backup. */
    private val patiently = http.newBuilder().readTimeout(30, TimeUnit.MINUTES).build()

    private val presses = Presses()

    /** The change to the sign-in that is under way. The server ends the old session before the answer brings the cookie of the new one. */
    @Volatile
    private var renewal: CompletableDeferred<Unit>? = null

    fun url(path: String): HttpUrl = checkNotNull(address.resolve("/$path")) { path }

    /** The address of the server without a path, the way a browser names where a page is from. */
    val origin: String get() = url("").toString().removeSuffix("/")

    /** Talks to the server and reads what it says. [body] goes out as JSON, together with the revision [since] that is known here. */
    suspend fun ask(method: String, path: String, body: JsonObject? = null, since: Long? = null, patient: Boolean = false): JsonElement {
        val press = if (method == "GET") null else presses.of("$method $path $body")
        val sent = (if (since == null) body else JsonObject(body.orEmpty() + ("since" to JsonPrimitive(since))))?.toString()
        val answer = send(request(method, path, sent?.toRequestBody(JSON), press), path, patient)
        presses.answered(press)
        return answer
    }

    /** The same for a file or a form. [what] tells it from any other one. */
    suspend fun upload(method: String, path: String, body: RequestBody, what: String, patient: Boolean = false): JsonElement {
        val press = presses.of("$method $path $what")
        val answer = send(request(method, path, body, press), path, patient)
        presses.answered(press)
        return answer
    }

    suspend fun load(path: String): ByteArray = file(path, "GET", http) { it.body.bytes() }

    /** Puts a file the server makes [into] another one, since a backup with all receipts can be larger than the memory. Tells the name it goes by. */
    suspend fun fetch(path: String, method: String, into: File): String = file(path, method, patiently) { answer ->
        into.sink().use { answer.body.source().readAll(it) }
        answer.header("content-disposition")?.let { NAME.find(it)?.groupValues?.get(1) } ?: path
    }

    private suspend fun <T> file(path: String, method: String, client: OkHttpClient, read: (Response) -> T): T = withContext(Dispatchers.IO) {
        reach(request(method, path, null, null), path, client).use { answer ->
            check(answer)
            try {
                read(answer)
            } catch (e: IOException) {
                throw Refused(Refused.OFFLINE)
            }
        }
    }

    /** Hears of changes. [told] gets the newest revision, or 0 where some were missed. */
    fun listen(opened: () -> Unit, told: (Long) -> Unit, ended: () -> Unit): EventSource {
        val patient = http.newBuilder().readTimeout(0, TimeUnit.SECONDS).build()
        val request = Request.Builder().url(url("api/events")).header("Accept", "text/event-stream").build()
        return EventSources.createFactory(patient).newEventSource(
            request,
            object : EventSourceListener() {
                override fun onOpen(eventSource: EventSource, response: Response) = opened()
                override fun onEvent(eventSource: EventSource, id: String?, type: String?, data: String) = told(data.toLongOrNull() ?: 0)
                override fun onClosed(eventSource: EventSource) = ended()
                override fun onFailure(eventSource: EventSource, t: Throwable?, response: Response?) = ended()
            },
        )
    }

    /** Forgets the sign-in on this phone. */
    fun forget() = cookies.clear()

    /** Leaves the sign-in of this phone to whatever server comes next. */
    fun detach() = cookies.detach()

    private fun request(method: String, path: String, body: RequestBody?, press: String?): Request = Request.Builder()
        .url(url("api/$path"))
        .method(method, body ?: if (method == "GET" || method == "DELETE") null else EMPTY)
        .apply { if (press != null) header("Idempotency-Key", press) }
        .build()

    private suspend fun send(request: Request, path: String, patient: Boolean): JsonElement = withContext(Dispatchers.IO) {
        reach(request, path, if (patient) patiently else http).use { answer ->
            check(answer)
            val said = try {
                answer.body.string()
            } catch (e: IOException) {
                throw Refused(Refused.OFFLINE)
            }
            if (answer.header("content-type")?.contains("json") != true) return@use JsonPrimitive(said)
            val read = try {
                WIRE.parseToJsonElement(said)
            } catch (e: SerializationException) {
                throw Refused(Refused.OFFLINE)
            }
            // An answer that took long has begun before the server knew how it would end.
            ((read as? JsonObject)?.get("error") as? JsonPrimitive)?.takeIf { it.isString }?.let { throw Refused(it.content) }
            read
        }
    }

    /** Asks once more where the session is said to be over, since another request may just be renewing it. */
    private suspend fun reach(request: Request, path: String, client: OkHttpClient): Response {
        val renews = path.startsWith("signin/") && request.method != "GET"
        val mine = if (renews) CompletableDeferred<Unit>().also { renewal = it } else null
        val answer = try {
            call(request, client)
        } finally {
            mine?.complete(Unit)
        }
        if (answer.code != 401 || refusal(answer).error !in ENDED) return answer
        answer.close()
        delay(RENEWED_MS)
        renewal?.await()
        return call(request, client)
    }

    private suspend fun call(request: Request, client: OkHttpClient): Response = suspendCancellableCoroutine { waiting ->
        val call = client.newCall(request)
        waiting.invokeOnCancellation { call.cancel() }
        call.enqueue(object : Callback {
            override fun onResponse(call: Call, response: Response) = waiting.resume(response)

            override fun onFailure(call: Call, e: IOException) {
                val print = trust.refused
                // A server with several addresses reports the first failure and carries the others along.
                val doubted = (listOf(e) + e.suppressed).any { it is SSLException }
                waiting.resumeWithException(if (doubted && print != null) Untrusted(print) else Refused(Refused.OFFLINE).also { it.initCause(e) })
            }
        })
    }

    private fun check(answer: Response) {
        if (!answer.isSuccessful) {
            val said = refusal(answer)
            throw Refused(said.error ?: if (answer.code >= 502) Refused.OFFLINE else Refused.INTERNAL, said.askPassword, said.askCode, said.retryAfter)
        }
        // The server never sends a page here, so that is the sign-in of a proxy in front of it.
        if (answer.header("content-type")?.contains("html") == true) throw Refused(Refused.OFFLINE)
    }

    private fun refusal(answer: Response): Refusal = try {
        WIRE.decodeFromString(answer.peekBody(PEEK).string())
    } catch (e: SerializationException) {
        Refusal()
    } catch (e: IOException) {
        Refusal()
    }

    private companion object {
        val JSON = "application/json".toMediaType()
        val EMPTY = ByteArray(0).toRequestBody()
        val NAME = Regex("filename=\"(.+)\"")
        val ENDED = setOf(Refused.SIGNED_OUT, Refused.SIGN_IN_FIRST)
        const val RENEWED_MS = 250L
        const val PEEK = 64L * 1024
    }
}

private fun trusted(pin: String, session: SSLSession): Boolean =
    (session.peerCertificates.firstOrNull() as? X509Certificate)?.let(::fingerprint) == pin

/** Gives every press of a button an id. The same press again, while nobody knows whether it went through, keeps its id, so the server counts it once. */
class Presses(private val now: () -> Long = System::currentTimeMillis) {
    /** A digest of what was sent, since that can be a PIN. */
    private var what: ByteString? = null
    private var id = ""
    private var at = 0L

    @Synchronized
    fun of(said: String): String {
        val digest = said.encodeUtf8().sha256()
        if (digest != what || now() - at >= RETRY_MS) id = ByteArray(16).also(RANDOM::nextBytes).joinToString("") { "%02x".format(it) }
        what = digest
        at = now()
        return id
    }

    @Synchronized
    fun answered(press: String?) {
        if (press == id) what = null
    }

    private companion object {
        val RANDOM = SecureRandom()
        const val RETRY_MS = 10 * 60_000L
    }
}

/** A command of the server, such as `command("sort", "id" to id)`. Sums in it are in cents. Null leaves a field out, and [JsonNull] empties it. */
fun command(name: String, vararg fields: Pair<String, Any?>): JsonObject = buildJsonObject {
    put("do", JsonPrimitive(name))
    for ((key, value) in fields) if (value != null) put(key, jsonOf(value))
}

/** Plain values as JSON. */
fun jsonOf(value: Any?): JsonElement = when (value) {
    null -> JsonNull
    is JsonElement -> value
    is String -> JsonPrimitive(value)
    is Number -> JsonPrimitive(value)
    is Boolean -> JsonPrimitive(value)
    is Map<*, *> -> JsonObject(value.entries.associate { (k, v) -> k.toString() to jsonOf(v) })
    is Iterable<*> -> JsonArray(value.map(::jsonOf))
    else -> error("no JSON for ${value::class}")
}
