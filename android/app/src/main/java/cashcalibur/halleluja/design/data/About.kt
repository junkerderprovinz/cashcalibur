package cashcalibur.halleluja.design.data

import kotlinx.serialization.Serializable

/** The versions of the server and of its database, and the newest one there is as far as it has looked. */
@Serializable
data class ServerVersion(val version: String, val sqlite: String = "", val newest: String? = null, val checkedAt: String? = null)
