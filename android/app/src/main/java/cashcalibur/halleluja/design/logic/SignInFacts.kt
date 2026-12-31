package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Encryption
import cashcalibur.halleluja.design.data.HeldPasskey
import cashcalibur.halleluja.design.data.OpenSession
import cashcalibur.halleluja.design.words.t

private val BROWSERS = listOf("Firefox/" to "Firefox", "Edg/" to "Edge", "OPR/" to "Opera", "Chrome/" to "Chrome", "Safari/" to "Safari", "okhttp/" to "CashCalibur")
private val SYSTEMS = listOf("Android" to "Android", "iPhone" to "iOS", "iPad" to "iOS", "Windows" to "Windows", "Mac OS X" to "macOS", "Linux" to "Linux", "okhttp/" to "Android")
private val PHONES = setOf("Android", "iOS")

private fun List<Pair<String, String>>.of(agent: String) = find { (mark) -> mark in agent }?.second

/** The device a session runs on, as its browser or this app gives itself away. */
fun deviceOf(agent: String): String {
    val (browser, system) = BROWSERS.of(agent) to SYSTEMS.of(agent)
    return if (browser != null && system != null) t("{browser} on {os}", "browser" to browser, "os" to system) else browser ?: system ?: t("Unknown device")
}

fun isPhone(agent: String): Boolean = SYSTEMS.of(agent) in PHONES

fun sessionLine(s: OpenSession): String = listOfNotNull(
    if (s.via == "passkey") t("Passkey") else t("Password"),
    s.from?.ifEmpty { null }?.let { t("from {from}", "from" to it) },
    t("last seen {when}", "when" to moment(s.lastSeen)),
).joinToString(" \u00b7 ")

fun passkeyLine(p: HeldPasskey): String = listOfNotNull(
    p.lastUsed?.let { t("Last used {when}", "when" to moment(it)) } ?: t("Never used"),
    if (p.here) t("works at this address") else t("only works at {address}", "address" to p.rpID),
    if (p.synced) t("synced across your devices") else null,
).joinToString(" \u00b7 ")

private val SIX = Regex("""\d{6}""")

/** Whether [typed] is a code as the authenticator app shows it. */
fun isAppCode(typed: String): Boolean = SIX.matches(typed.trim())

/** Whether [typed] is that or has the length of a recovery code, which people write with spaces and dashes. */
fun isAnyCode(typed: String): Boolean = isAppCode(typed) || typed.count { !it.isWhitespace() && it != '-' } in RECOVERY

private val RECOVERY = setOf(10, 20)

/** A key in groups of four, which are easier to type over. */
fun inFours(key: String): String = key.chunked(4).joinToString(" ")

/** What the card about the encryption says. */
class Guarded(val title: String, val line: String, val safe: Boolean)

fun guardOf(e: Encryption, locked: Boolean): Guarded = when {
    e.sealed && !e.readable -> Guarded(t("Everything is encrypted"), t("The longer your password, the harder it is to break into a stolen copy."), true)
    e.sealed -> Guarded(t("The key is not protected"), t("CashCalibur finds nothing on this machine to lock its key with, so a copy of the folder can still be read."), false)
    locked -> Guarded(t("Not encrypted"), t("Sign out and in again once, and CashCalibur encrypts everything with your password."), false)
    else -> Guarded(t("Not encrypted"), t("Set a password and CashCalibur encrypts everything it keeps."), false)
}
