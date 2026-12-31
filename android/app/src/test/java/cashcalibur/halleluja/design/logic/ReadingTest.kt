package cashcalibur.halleluja.design.logic

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ReadingTest {
    @Test
    fun `a server in the own network keeps the bookings at home`() {
        val home = listOf(
            "http://192.168.1.5:11434", "http://ki-server:11434", "ki-server:11434", "localhost:1234", "http://127.0.0.1", "10.1.2.3", "http://172.20.0.2:8000", "http://100.64.0.7",
            "http://[::1]:8080", "http://[fd00::1]", "http://[fe80::1]:80", "https://ki.local", "ki.lan:80", "https://ki.home.arpa/v1", "ki.fritz.box",
        )
        for (address in home) assertNull(address, goesTo(address))
    }

    @Test
    fun `any other address is named`() {
        assertEquals("api.example.com", goesTo("https://api.example.com/v1"))
        assertEquals("api.example.com", goesTo(" api.example.com:443 "))
        assertEquals("8.8.8.8", goesTo("http://8.8.8.8:80"))
        assertEquals("ki.example", goesTo("https://localhost@ki.example"))
        assertEquals("192.168.1.5.example.com", goesTo("https://192.168.1.5.example.com"))
        assertEquals("172.32.0.1", goesTo("http://172.32.0.1"))
        assertEquals("2606:4700::1111", goesTo("http://[2606:4700::1111]"))
    }

    @Test
    fun `nothing typed yet leads nowhere`() {
        assertNull(goesTo(""))
        assertNull(goesTo("http://"))
    }

    @Test
    fun `only an online service has a reader`() {
        assertEquals("Anthropic", readerOf("claude"))
        assertNull(readerOf("ollama"))
    }
}
