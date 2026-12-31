package cashcalibur.halleluja.design.net

/**
 * What the server refused, with its [code], or [OFFLINE] when it was not there at all. With [askPassword] the
 * password is enough to go on with a sign-in that is too old, and with [askCode] a code of the second factor has to
 * come along. [retryAfter] is in seconds.
 */
class Refused(
    val code: String,
    val askPassword: Boolean = false,
    val askCode: Boolean = false,
    val retryAfter: Int = 0,
) : Exception(code) {
    companion object {
        const val OFFLINE = "offline"
        const val INTERNAL = "internal"
        const val SIGNED_OUT = "signed_out"
        const val SIGN_IN_FIRST = "signInFirst"
    }
}

/** The server shows a certificate that Android cannot verify. [fingerprint] is what the person can compare. */
class Untrusted(val fingerprint: String) : Exception(fingerprint)

/** Runs a request and tells why the server turned it down, or null if it went through. */
inline fun refusalOf(ask: () -> Unit): String? = try {
    ask()
    null
} catch (e: Refused) {
    e.code
} catch (e: Untrusted) {
    Refused.OFFLINE
}
