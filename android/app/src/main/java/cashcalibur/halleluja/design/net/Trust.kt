package cashcalibur.halleluja.design.net

import java.security.KeyStore
import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import javax.net.ssl.TrustManagerFactory
import javax.net.ssl.X509TrustManager

/** The SHA-256 of a certificate, in pairs of hex digits as browsers show it. */
fun fingerprint(certificate: X509Certificate): String =
    MessageDigest.getInstance("SHA-256").digest(certificate.encoded).joinToString(":") { "%02X".format(it) }

/** Trusts what Android trusts, and the one certificate with the fingerprint [pin]. The last one it refused is in [refused]. */
class PinnedTrust(private val pin: String?) : X509TrustManager {
    private val system = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm())
        .apply { init(null as KeyStore?) }
        .trustManagers.filterIsInstance<X509TrustManager>().first()

    @Volatile
    var refused: String? = null
        private set

    override fun checkClientTrusted(chain: Array<X509Certificate>, authType: String) = system.checkClientTrusted(chain, authType)

    override fun checkServerTrusted(chain: Array<X509Certificate>, authType: String) {
        val print = fingerprint(chain[0])
        if (print == pin) return
        try {
            system.checkServerTrusted(chain, authType)
        } catch (e: CertificateException) {
            refused = print
            throw e
        }
    }

    override fun getAcceptedIssuers(): Array<X509Certificate> = system.acceptedIssuers
}
