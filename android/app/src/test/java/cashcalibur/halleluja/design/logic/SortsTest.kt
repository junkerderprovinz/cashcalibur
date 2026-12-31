package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.account
import java.io.File
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class SortsTest {
    @Test
    fun `a name makes the same sort plain here as on the server`() {
        val names = Json.decodeFromString<Map<String, String?>>(File("../../server/tests/account-names.json").readText())
        assertEquals(names, names.mapValues { (name) -> Sort.guess(name)?.id })
    }

    @Test
    fun `the choice offers every sort once`() = assertEquals(Sort.entries.sorted(), Sort.runs.flatMap { it.second }.sorted())

    @Test
    fun `what somebody said of an account beats its kind`() {
        assertEquals(Sort.Savings, account().copy(kind = "sparen").said)
        assertEquals(Sort.CreditCard, account().copy(sort = Sort.CreditCard.id).said)
    }

    @Test
    fun `coins and a credit card never pay for the everyday`() {
        assertNull(account().copy(kind = CRYPTO).everyday)
        assertNull(account().copy(sort = Sort.CreditCard.id).everyday)
        assertEquals(0, account().everyday)
    }
}
