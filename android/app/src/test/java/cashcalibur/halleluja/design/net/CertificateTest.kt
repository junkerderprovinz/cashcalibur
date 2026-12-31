package cashcalibur.halleluja.design.net

import kotlinx.coroutines.runBlocking
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import okhttp3.tls.HandshakeCertificates
import okhttp3.tls.HeldCertificate
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

class CertificateTest {
    private val own = HeldCertificate.Builder().commonName("tower").build()
    private val web = MockWebServer()

    @Before
    fun start() {
        web.useHttps(HandshakeCertificates.Builder().heldCertificate(own).build().sslSocketFactory())
        web.start()
        web.enqueue(MockResponse.Builder().addHeader("content-type", "application/json").body("{}").build())
    }

    @After
    fun stop() = web.close()

    private fun server(pin: String?) = Server(web.url("/"), Cookies(web.url("/"), null), pin) { "en" }

    private fun printOf(pin: String?): String? = runBlocking {
        try {
            server(pin).ask("GET", "health")
            null
        } catch (e: Untrusted) {
            e.fingerprint
        }
    }

    @Test
    fun `a certificate nobody vouches for shows its fingerprint`() = assertEquals(fingerprint(own.certificate), printOf(null))

    @Test
    fun `the certificate somebody has compared is trusted`() = assertEquals(null, printOf(fingerprint(own.certificate)))

    @Test
    fun `another one than that is not`() = assertEquals(fingerprint(own.certificate), printOf("AA:BB"))
}
