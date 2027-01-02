package cashcalibur.halleluja.design.data

import kotlinx.serialization.Serializable

/** The version of the server, those of what it is built on, and the newest one there is as far as it has looked. */
@Serializable
data class ServerVersion(val version: String, val parts: Map<String, String> = emptyMap(), val newest: String? = null, val checkedAt: String? = null)
