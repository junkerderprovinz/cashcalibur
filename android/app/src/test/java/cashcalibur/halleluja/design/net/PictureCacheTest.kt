package cashcalibur.halleluja.design.net

import coil3.network.NetworkHeaders
import coil3.network.NetworkRequest
import coil3.network.NetworkResponse
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

private const val HOUR = 3_600_000L

class PictureCacheTest {
    private val request = NetworkRequest("http://money.example/kat/weich-geld.webp")

    private fun kept(code: Int = 200, tag: String? = "W/\"abc\"") = NetworkResponse(
        code = code,
        responseMillis = 0,
        headers = NetworkHeaders.Builder().apply { if (tag != null) set("ETag", tag) }.build(),
    )

    @Test
    fun `a picture is taken from the phone for a day`() {
        val picture = kept()
        assertSame(picture, PictureCache.look(picture, request, 23 * HOUR).response)
    }

    @Test
    fun `after a day the server is asked whether the picture is still the same`() {
        val look = PictureCache.look(kept(), request, 25 * HOUR)
        assertNull(look.response)
        assertEquals("W/\"abc\"", look.request?.headers?.get("If-None-Match"))
    }

    @Test
    fun `a picture without a tag is loaded again after a day`() {
        assertSame(request, PictureCache.look(kept(tag = null), request, 25 * HOUR).request)
    }

    @Test
    fun `a phone whose clock went back asks again`() {
        assertNull(PictureCache.look(kept(), request, -HOUR).response)
    }

    @Test
    fun `an error on the phone counts for nothing`() {
        assertSame(request, PictureCache.look(kept(code = 404, tag = null), request, HOUR).request)
    }

    @Test
    fun `only pictures are kept`() {
        assertTrue(PictureCache.keeps(200))
        assertTrue(PictureCache.keeps(304))
        for (code in listOf(302, 401, 404, 502)) assertFalse("$code", PictureCache.keeps(code))
    }
}
