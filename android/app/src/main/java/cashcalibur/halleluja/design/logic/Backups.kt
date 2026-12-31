package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Backup
import cashcalibur.halleluja.design.data.KeptBackups
import cashcalibur.halleluja.design.data.Plan
import cashcalibur.halleluja.design.data.Restored
import cashcalibur.halleluja.design.words.Language
import cashcalibur.halleluja.design.words.Words
import cashcalibur.halleluja.design.words.sentence
import cashcalibur.halleluja.design.words.t
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import kotlin.math.min
import kotlin.math.roundToInt

/** What can be wrong with the folder of the backups, which is said under its field. */
val FOLDER_TROUBLE = setOf("folder_unusable", "folder_unmapped")

/** When the [plan] is due next: its number of days after the [latest] backup, but never in the past. */
fun nextBackup(plan: Plan, latest: LocalDateTime?, now: LocalDateTime): LocalDateTime {
    val from = latest?.plusDays(plan.everyDays.toLong()) ?: now
    val due = from.toLocalDate().atTime(LocalTime.parse(plan.at))
    if (due > now) return due
    val today = now.toLocalDate().atTime(due.toLocalTime())
    return if (today > now) today else today.plusDays(1)
}

private fun nextLine(due: LocalDateTime, today: LocalDate): String {
    val at = due.toLocalTime().toString()
    val pattern = if (Words.language == Language.German) "d. MMM" else "d MMM"
    return when (ChronoUnit.DAYS.between(today, due.toLocalDate())) {
        0L -> t("next today at {at}", "at" to at)
        1L -> t("next tomorrow at {at}", "at" to at)
        else -> t("next on {day} at {at}", "day" to due.format(DateTimeFormatter.ofPattern(pattern, Words.language.locale)), "at" to at)
    }
}

/** When the server backed itself up last and when it does so again. */
fun backupLine(plan: Plan, latest: Backup?, now: Instant = Instant.now(), zone: ZoneId = ZoneId.systemDefault()): String {
    val here = LocalDateTime.ofInstant(now, zone)
    val last = if (latest == null) t("No backup yet") else t("Backed up {when}", "when" to ago(latest.at, now.toEpochMilli()))
    if (!plan.on) return last
    return "$last \u00b7 ${nextLine(nextBackup(plan, latest?.let { LocalDateTime.ofInstant(it.made, zone) }, here), here.toLocalDate())}"
}

enum class Slot { Kept, Next, Free }

private const val SLOTS = 30

/** A mark for each backup there is room for. More than thirty share the room of thirty. */
fun backupSlots(stored: Int, plan: Plan): List<Slot> {
    val room = min(plan.keep, SLOTS)
    val kept = if (plan.keep > SLOTS) (min(stored, plan.keep) / plan.keep.toDouble() * room).roundToInt() else min(stored, plan.keep)
    return List(room) { if (it < kept) Slot.Kept else if (it == kept && plan.on) Slot.Next else Slot.Free }
}

/** What went wrong with the last backup, apart from its folder. */
fun Books.backupFailures(kept: KeptBackups): List<String> {
    val trouble = kept.trouble?.takeIf { it !in FOLDER_TROUBLE }?.let { sentence(it) }
    val lost = data.bookings.filter { it.id in kept.lost }
    val receipts = if (lost.size > 3) {
        listOf(t("{n} receipts can no longer be read and are missing from the backup.", "n" to lost.size))
    } else {
        lost.map { t("The receipt for {name} from {day} can no longer be read and is missing from the backup.", "name" to nameOf(it), "day" to shortDay(it.day)) }
    }
    return listOfNotNull(trouble) + receipts
}

/** What to say once a backup has taken the place of everything that was there. */
fun restoredLine(done: Restored): String = listOfNotNull(
    t("The backup has been restored."),
    done.before?.let { t("What was here before is in the backup folder as a backup of its own.") },
    if (done.unguarded.isEmpty()) null else t("Two-factor authentication is now off for {people}. It can be set up again under Settings > Lock.", "people" to joined(done.unguarded.map { if (it.owner) t("you") else it.name })),
).joinToString(" ")
