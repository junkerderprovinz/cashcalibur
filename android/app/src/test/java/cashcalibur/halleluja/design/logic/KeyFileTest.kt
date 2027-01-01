package cashcalibur.halleluja.design.logic

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

private const val ID = "3f2b8a10-5c4d-4e6f-8a7b-9c0d1e2f3a4b"

class KeyFileTest {
    @Test
    fun `the key file is named after its application`() = assertEquals(ID, applicationIn("$ID.pem"))

    @Test
    fun `a second download of the same file still names it`() = assertEquals(ID, applicationIn("$ID (1).pem"))

    @Test
    fun `a file that was renamed names nothing`() {
        assertNull(applicationIn("enable-banking.pem"))
        assertNull(applicationIn("${ID}77.pem"))
    }
}
