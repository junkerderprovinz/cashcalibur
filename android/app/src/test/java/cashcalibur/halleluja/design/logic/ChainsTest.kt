package cashcalibur.halleluja.design.logic

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ChainsTest {
    @Test
    fun `an address says which coin it belongs to`() {
        assertEquals(Chain.Bitcoin, Chain.of("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"))
        assertEquals(Chain.Bitcoin, Chain.of(" 1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa "))
        assertEquals(Chain.Litecoin, Chain.of("ltc1qw508d6qejxtdg4y5r3zarvary0c5xw7kgmn4n9"))
        assertEquals(Chain.Solana, Chain.of("9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM"))
        assertEquals(Chain.Ethereum, Chain.of("0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed"))
    }

    @Test
    fun `capitals from a QR code are the same address, with or without a zero in it`() {
        assertEquals(Chain.Bitcoin, Chain.of("BC1QW508D6QEJXTDG4Y5R3ZARVARY0C5XW7KV8F3T4"))
        assertEquals(Chain.Bitcoin, Chain.of("BC1QW5Z8D6QEJXTDG4Y5R3ZARVARYZC5XW7KV8F3T4"))
        assertEquals(Chain.Litecoin, Chain.of("LTC1QW5Z8D6QEJXTDG4Y5R3ZARVARYZC5XW7KGMN4N9"))
        assertNull(Chain.of("BC1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"))
    }

    @Test
    fun `whatever could spend the money is recognised as secret`() {
        for (secret in listOf("xprv9s21ZrQH143K", "a".repeat(64), "0x" + "b".repeat(64), "5" + "K".repeat(50), "one two three four five six")) assertTrue(secret, isSecret(secret))
        for (public in listOf("xpub6CUGRUonZSQ4", "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed", "bc1 qw5 08d", "")) assertFalse(public, isSecret(public))
    }

    @Test
    fun `an extended key stands for a whole wallet`() {
        assertTrue(isMany(" zpub6rFR7y4Q2AijB"))
        assertFalse(isMany("bc1qw508d6"))
    }

    @Test
    fun `a pasted key loses its frame`() = assertEquals("MHcCAQEE", bareKey("-----BEGIN EC PRIVATE KEY----- MHcCAQEE -----END EC PRIVATE KEY-----"))
}
