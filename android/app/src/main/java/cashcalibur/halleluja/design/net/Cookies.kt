package cashcalibur.halleluja.design.net

import okhttp3.Cookie
import okhttp3.CookieJar
import okhttp3.HttpUrl

/** Where the cookies of the server are kept between two starts. */
interface Shelf {
    fun read(): String?
    fun write(text: String?)
}

/** Keeps the cookies of one server, which are its sign-in. Those with an end go to the [shelf]. */
class Cookies(private val server: HttpUrl, private var shelf: Shelf?) : CookieJar {
    private val kept = LinkedHashMap<String, Cookie>()

    init {
        shelf?.read()?.lines()?.mapNotNull { Cookie.parse(server, it) }?.forEach { kept[keyOf(it)] = it }
    }

    @Synchronized
    override fun loadForRequest(url: HttpUrl): List<Cookie> {
        val now = System.currentTimeMillis()
        kept.values.removeAll { it.expiresAt < now }
        return kept.values.filter { it.matches(url) }
    }

    @Synchronized
    override fun saveFromResponse(url: HttpUrl, cookies: List<Cookie>) {
        if (url.host != server.host || cookies.isEmpty()) return
        val now = System.currentTimeMillis()
        for (cookie in cookies) if (cookie.expiresAt < now) kept.remove(keyOf(cookie)) else kept[keyOf(cookie)] = cookie
        store()
    }

    @Synchronized
    fun clear() {
        kept.clear()
        store()
    }

    /** Wipes what is kept and keeps nothing from here on, while the last request may still use the sign-in. */
    @Synchronized
    fun detach() {
        shelf?.write(null)
        shelf = null
    }

    private fun store() {
        shelf?.write(kept.values.filter { it.persistent }.joinToString("\n").ifEmpty { null })
    }

    private fun keyOf(cookie: Cookie) = cookie.name + cookie.path
}
