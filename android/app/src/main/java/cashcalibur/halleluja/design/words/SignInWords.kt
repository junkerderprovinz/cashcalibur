package cashcalibur.halleluja.design.words

import cashcalibur.halleluja.design.data.Removed
import cashcalibur.halleluja.design.net.Refused

/** What to tell the person when the sign-in turns something down. It has codes of its own. */
fun signInSentence(e: Refused): String = when (e.code) {
    Refused.SIGN_IN_FIRST -> sentence(Refused.SIGNED_OUT)
    "notFound" -> sentence("not_found")
    "notOwner" -> sentence("owner_only")
    "wrongPassword" -> sentence("wrong_password")
    "passwordTaken" -> sentence("password_taken")
    "passwordNeeded" -> t("As long as someone else is here, everyone needs a password.")
    "passwordMissing" -> sentence("password_missing")
    "passwordLong" -> sentence("password_too_long")
    "nameInvalid" -> t("The name is too long.")
    "setPasswordFirst" -> t("Set a password for this first.")
    "throttled" -> t("Too many tries. You can go on in {retry} seconds.", "retry" to e.retryAfter)
    "throttledLong" -> t("Too many tries. You can go on in {retry} minutes.", "retry" to e.retryAfter)
    "wrongCode" -> t("The code is wrong. Use the one your app is showing right now.")
    "stepExpired" -> t("That took too long. Please sign in again.")
    "setupExpired" -> t("That took too long. Please start again.")
    "twoFactorOn" -> t("Two-factor authentication is already on.")
    "twoFactorOff" -> t("Two-factor authentication is already off.")
    "resetRefused" -> t("The code is wrong or has expired.")
    "confirmOff" -> sentence("signInAgain")
    else -> sentence(e)
}

/** What a new password has cost. */
fun afterReset(removed: Removed): String {
    val gone = buildList {
        if (removed.twoFactor) add(t("Two-factor authentication is off."))
        if (removed.passkeys > 0) add(plural(removed.passkeys, "Your passkey is deleted.", "Your {n} passkeys are deleted."))
        if (isNotEmpty()) add(t("You can set this up again under Settings > Lock."))
    }
    return (listOf(t("All other devices are signed out.")) + gone).joinToString(" ")
}
