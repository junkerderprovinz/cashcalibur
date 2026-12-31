package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.asset
import cashcalibur.halleluja.design.data.Ki
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class ServicesTest {
    @Before
    fun german() = speak(Language.German)

    private fun like(word: String) = servicesLike(word).map { it.name }

    @Test
    fun `a service goes by the name of its product and is found by its maker too`() {
        assertEquals("ChatGPT", serviceOf("openai")?.name)
        assertTrue("ChatGPT" in like("openai"))
        assertEquals(listOf("Gemini"), like("Google"))
        assertEquals(listOf("DeepSeek", "MiniMax"), like(" china "))
        assertEquals(emptyList<String>(), like("gibt es nicht"))
    }

    @Test
    fun `a service of one's own is found by the word on its connection`() = assertEquals(listOf("Anderer"), like("eigene"))

    @Test
    fun `every service has a mark or a sign of the app`() {
        val marks = Json.parseToJsonElement(asset("looks.json")).toString()
        for (s in services) if (s.id != OWN_SERVER) assertTrue(s.id, "\"${s.mark}\"" in marks)
    }

    @Test
    fun `a server in the own network keeps the bookings at home`() {
        for (address in listOf(
            "http://192.168.1.5:11434", "http://ki-server:11434", "ki-server:11434", "localhost:1234", "http://127.0.0.1", "10.1.2.3", "http://172.20.0.2:8000", "http://100.64.0.7",
            "http://[::1]:8080", "http://[fd00::1]", "http://[fe80::1]:80", "https://ki.local", "ki.lan:80", "https://ki.home.arpa/v1", "ki.fritz.box",
        )) assertNull(address, goesTo(address))
    }

    @Test
    fun `any other address is named`() {
        for ((address, host) in listOf(
            "https://api.example.com/v1" to "api.example.com",
            " api.example.com:443 " to "api.example.com",
            "http://8.8.8.8:80" to "8.8.8.8",
            "https://localhost@ki.example" to "ki.example",
            "https://10.example.com" to "10.example.com",
            "https://192.168.1.5.example.com" to "192.168.1.5.example.com",
            "http://172.32.0.1" to "172.32.0.1",
            "http://[2606:4700::1111]" to "[2606:4700::1111]",
            "https://api.example.com./v1" to "api.example.com",
        )) assertEquals(host, goesTo(address))
    }

    @Test
    fun `nothing typed yet leads nowhere`() {
        for (address in listOf("", "http://", ".")) assertNull(address, goesTo(address))
    }

    private val ollama get() = serviceOf("ollama")!!
    private val claude get() = serviceOf("claude")!!

    @Test
    fun `a saved key counts only for the service and the address it was given for`() {
        val ki = Ki(on = true, service = "ollama", address = "http://tower:11434", hasKey = true)
        assertTrue(Connecting(ollama, " http://tower:11434 ", "").keeps(ki))
        assertFalse(Connecting(ollama, "http://other:11434", "").keeps(ki))
        assertFalse(Connecting(claude, "", "").keeps(ki))
        assertTrue(Connecting(claude, "", "").keeps(ki.copy(service = "claude", address = "")))
    }

    @Test
    fun `an online service needs a key and an own one an address`() {
        assertFalse(Connecting(claude, "", " ").isReady(Ki()))
        assertTrue(Connecting(claude, "", "k").isReady(Ki()))
        assertFalse(Connecting(ollama, " ", "").isReady(Ki()))
        assertTrue(Connecting(ollama, "tower", "").isReady(Ki()))
    }

    @Test
    fun `what is asked for names no key while the saved one is meant`() {
        val ki = Ki(on = true, service = "claude", hasKey = true)
        assertEquals("""{"service":"claude","address":""}""", Connecting(claude, "ignored", "").access(ki).toString())
        assertEquals("""{"service":"claude","address":"","key":"k"}""", Connecting(claude, "", " k ").access(ki).toString())
        assertEquals("""{"service":"ollama","address":"tower","key":""}""", Connecting(ollama, " tower ", "").access(ki).toString())
    }

    @Test
    fun `connecting a service switches on what is shown as on`() {
        val patch = Connecting(ollama, "http://tower:11434", "").patch(Ki(notes = false), "small")
        assertEquals(
            """{"on":true,"ask":true,"review":true,"sort":true,"notes":false,"receipts":true,"finds":true,"saving":true,"entry":true,"service":"ollama","address":"http://tower:11434","key":"","model":"small"}""",
            patch.toString(),
        )
    }

    @Test
    fun `an address is short on the row of its connection`() {
        assertEquals(listOf("tower", "10.0.0.2", "ki.local"), listOf("http://tower:11434", "10.0.0.2:80/v1", "https://ki.local/").map(::hostIn))
    }
}
