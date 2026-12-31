package cashcalibur.halleluja.design.net

import coil3.network.CacheStrategy
import coil3.network.CacheStrategy.ReadResult
import coil3.network.CacheStrategy.WriteResult
import coil3.network.NetworkRequest
import coil3.network.NetworkResponse
import coil3.request.Options

private const val DAY = 86_400_000L

/**
 * Keeps pictures on the phone and asks once a day whether they have changed. By itself Coil also keeps the error of a
 * server that is just starting, and the picture would then be missing for good.
 */
object PictureCache : CacheStrategy {
    override suspend fun read(cacheResponse: NetworkResponse, networkRequest: NetworkRequest, options: Options) =
        look(cacheResponse, networkRequest, System.currentTimeMillis())

    override suspend fun write(cacheResponse: NetworkResponse?, networkRequest: NetworkRequest, networkResponse: NetworkResponse, options: Options) =
        if (keeps(networkResponse.code)) CacheStrategy.DEFAULT.write(cacheResponse, networkRequest, networkResponse, options) else WriteResult.DISABLED

    fun look(kept: NetworkResponse, request: NetworkRequest, now: Long): ReadResult {
        if (!keeps(kept.code)) return ReadResult(request)
        if (now - kept.responseMillis in 0..DAY) return ReadResult(kept)
        val tag = kept.headers["ETag"] ?: return ReadResult(request)
        return ReadResult(request.copy(headers = request.headers.newBuilder().set("If-None-Match", tag).build()))
    }

    fun keeps(code: Int): Boolean = code in 200..299 || code == 304
}
