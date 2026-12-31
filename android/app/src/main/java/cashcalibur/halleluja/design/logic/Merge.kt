package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.net.WIRE
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonObject

/** What a window saves: the fields that were changed in it, and the others as they are by [now], since another device may have changed those. */
inline fun <reified T> onlyChanges(opened: T, typed: T, now: T): T {
    val (before, after, current) = listOf(opened, typed, now).map { WIRE.encodeToJsonElement(it).jsonObject }
    return WIRE.decodeFromJsonElement(onlyChanges(before, after, current))
}

/** A field that is missing on one side has been emptied there. */
fun onlyChanges(opened: JsonObject, typed: JsonObject, now: JsonObject): JsonObject = JsonObject(
    buildMap {
        for (key in now.keys + typed.keys) (if (typed[key] == opened[key]) now else typed)[key]?.let { put(key, it) }
    },
)
