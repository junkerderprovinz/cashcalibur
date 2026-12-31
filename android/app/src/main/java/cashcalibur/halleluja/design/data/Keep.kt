package cashcalibur.halleluja.design.data

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.core.content.edit
import cashcalibur.halleluja.design.net.Shelf
import java.security.GeneralSecurityException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** What this phone remembers between two starts. */
interface Keep {
    operator fun get(key: String): String?
    operator fun set(key: String, value: String?)
}

/** The figures the widget showed last, which go with the sign-in. */
const val GLANCE = "glance"

/** The tags of the messages this phone has shown, which go with the sign-in too. */
const val TOLD = "told"

class Preferences(context: Context) : Keep {
    private val store = context.getSharedPreferences("cashcalibur", Context.MODE_PRIVATE)
    override fun get(key: String): String? = store.getString(key, null)
    override fun set(key: String, value: String?) = store.edit { if (value == null) remove(key) else putString(key, value) }
}

/** Seals the sign-in with a key that never leaves the phone. */
class SealedShelf(private val keep: Keep) : Shelf {
    override fun read(): String? = keep[NAME]?.let { sealed ->
        try {
            val bytes = Base64.decode(sealed, Base64.NO_WRAP)
            String(cipher(Cipher.DECRYPT_MODE, bytes.copyOf(IV)).doFinal(bytes, IV, bytes.size - IV))
        } catch (e: GeneralSecurityException) {
            // A phone that was reset has lost the key, and whoever holds it can sign in again.
            keep[NAME] = null
            null
        }
    }

    override fun write(text: String?) {
        keep[NAME] = text?.let {
            val cipher = cipher(Cipher.ENCRYPT_MODE, null)
            Base64.encodeToString(cipher.iv + cipher.doFinal(it.toByteArray()), Base64.NO_WRAP)
        }
    }

    private fun cipher(mode: Int, iv: ByteArray?): Cipher = Cipher.getInstance("AES/GCM/NoPadding").apply {
        if (iv == null) init(mode, key()) else init(mode, key(), GCMParameterSpec(TAG_BITS, iv))
    }

    private fun key(): SecretKey {
        val store = KeyStore.getInstance(STORE).apply { load(null) }
        (store.getKey(NAME, null) as? SecretKey)?.let { return it }
        val spec = KeyGenParameterSpec.Builder(NAME, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE).apply { init(spec) }.generateKey()
    }

    private companion object {
        const val STORE = "AndroidKeyStore"
        const val NAME = "signin"
        const val IV = 12
        const val TAG_BITS = 128
    }
}
