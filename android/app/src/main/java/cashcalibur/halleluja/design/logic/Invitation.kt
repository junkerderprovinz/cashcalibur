package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.words.t
import java.net.URLEncoder
import okhttp3.HttpUrl

fun linkOf(server: HttpUrl, code: String): String = "$server#/einladung/$code"

/** What goes out to [name] with the [link] of their invitation. */
class Invitation(name: String, val link: String) {
    val title: String = t("Invitation to CashCalibur")
    val text: String = t("Hello {name}, here's your personal link to CashCalibur. Open it and choose a password, and you're in. It's valid for seven days and works only once.", "name" to name)

    /** The same as the address of a mail that has no receiver yet. */
    val mail: String get() = "mailto:?subject=${escaped(title)}&body=${escaped("$text\r\n\r\n$link")}"
}

// Mail apps show the plus of a form as it is.
private fun escaped(text: String) = URLEncoder.encode(text, "UTF-8").replace("+", "%20")
