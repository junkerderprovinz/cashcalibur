package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Papers
import cashcalibur.halleluja.design.data.Sender
import cashcalibur.halleluja.design.words.t

private fun lines(vararg parts: String?) = parts.mapNotNull { it?.trim()?.ifEmpty { null } }.joinToString("\n")

fun letterTitle(c: Contract): String = t("Cancellation of {contract}", "contract" to c.name)

/** The letter that cancels a contract, without the parts nobody filled in. */
fun letterFor(c: Contract, me: Sender, customer: String): String {
    val p = c.papers ?: Papers()
    val end = wayOut(c)?.end?.takeIf { it > Now.today }
    val name = me.name.trim().ifEmpty { t("Your name") }
    val numbers = listOfNotNull(
        customer.trim().ifEmpty { null }?.let { t("Customer number {number}", "number" to it) },
        p.number?.trim()?.ifEmpty { null }?.let { t("Contract number {number}", "number" to it) },
    ).joinToString(", ")
    return listOf(
        lines(name, me.street, me.town),
        lines(p.company, p.street, p.town),
        farDay(Now.today),
        lines(letterTitle(c), numbers),
        t("Dear Sir or Madam,"),
        if (end == null) t("I am writing to cancel my contract with effect from the earliest possible date.") else t("I am writing to cancel my contract with effect from {day}, or failing that from the earliest possible date.", "day" to farDay(end)),
        t("Please confirm in writing that you have received this cancellation and when the contract ends."),
        "${t("Yours faithfully,")}\n$name",
    ).filter { it.isNotEmpty() }.joinToString("\n\n")
}
