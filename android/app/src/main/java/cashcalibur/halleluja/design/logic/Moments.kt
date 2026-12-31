package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.words.Language
import cashcalibur.halleluja.design.words.Words
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

private fun Instant.shown(pattern: String, zone: ZoneId): String = atZone(zone).format(DateTimeFormatter.ofPattern(pattern, Words.language.locale))

/** A day and a time of day, such as 21 Nov 2026, 14:05. */
fun moment(at: Instant, zone: ZoneId = ZoneId.systemDefault()): String = at.shown(if (Words.language == Language.German) "d. MMM yyyy, HH:mm" else "d MMM yyyy, HH:mm", zone)
fun clock(at: Instant, zone: ZoneId = ZoneId.systemDefault()): String = at.shown("HH:mm", zone)
