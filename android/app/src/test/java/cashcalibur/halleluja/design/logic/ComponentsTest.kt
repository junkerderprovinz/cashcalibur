package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.ServerVersion
import org.junit.Assert.assertEquals
import org.junit.Test

class ComponentsTest {
    private val known = ServerVersion(
        "1.0.0",
        parts = mapOf("Argon2" to "0.6.0", "ChaCha20-Poly1305" to "0.11.0", "SQLCipher" to "4.10.0", "SQLite" to "3.54.1", "aws-lc-rs" to "1.20.0"),
    )

    @Test
    fun `everything that encrypts or keeps the data is listed from A to Z`() {
        val listed = componentsOf(known).map { "${it.name} ${it.version}" }
        assertEquals(listOf("Argon2 0.6.0", "aws-lc-rs 1.20.0", "ChaCha20-Poly1305 0.11.0", "SQLCipher 4.10.0", "SQLite 3.54.1"), listed)
    }

    @Test
    fun `nothing is listed until the server answers`() {
        assertEquals(emptyList<Component>(), componentsOf(null))
    }
}
