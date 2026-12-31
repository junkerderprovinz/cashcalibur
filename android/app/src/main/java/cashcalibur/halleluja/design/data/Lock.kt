package cashcalibur.halleluja.design.data

import java.time.Instant
import kotlinx.serialization.Serializable

/** A device somebody is signed in on. */
@Serializable
data class OpenSession(val id: String, val via: String = "password", val seen: String, val from: String? = null, val agent: String = "", val current: Boolean = false) {
    val lastSeen: Instant get() = Instant.parse(seen)
}

/** A passkey, which only the web interface can make and use. */
@Serializable
data class HeldPasskey(val id: String, val name: String = "", val created: String, val rpID: String = "", val synced: Boolean = false, val here: Boolean = false, val used: String? = null) {
    val added: Instant get() = Instant.parse(created)
    val lastUsed: Instant? get() = used?.let(Instant::parse)
}

/** What an authenticator app needs: the secret to type in and the address of the QR code. */
@Serializable
data class FactorKey(val secret: String, val uri: String)

/** How the server keeps its data. [readable] means that its key lies open beside it, and [renewed] is when it last got another. */
@Serializable
data class Encryption(val sealed: Boolean = false, val readable: Boolean = false, val codes: Int = 0, val renewed: String? = null)

/** What the page of the lock shows. Somebody who has no password has nothing of the rest. */
data class LockFacts(
    val me: SignedIn,
    val minPassword: Int,
    val sessions: List<OpenSession> = emptyList(),
    val passkeys: List<HeldPasskey> = emptyList(),
    val encryption: Encryption? = null,
)

/** A password that was just changed, which a new key for the data has to know as well. */
class Changed(val password: String, val old: String)
