package cashcalibur.halleluja.design.logic

// What a TAN generator reads from the blinking bars, following the rules of the banks for chipTAN (HHD 1.3 and 1.4).

private const val CONTROL = 0x80
private const val LETTERS = 0x40
private const val LENGTH = 0x3f
private const val FIELDS = 4

private class Field(val control: String, val data: String, val newer: Boolean) {
    val digits = data.all { it in '0'..'9' }
    val inside = if (digits) data + (if (data.length % 2 == 1) "F" else "") else data.map { hex(it.code, 2) }.joinToString("")
    val length: String
        get() {
            val bytes = inside.length / 2
            return if (!digits && !newer) "1${hex(bytes, 1)}" else hex(bytes + (if (digits) 0 else LETTERS) + (if (control.isEmpty()) 0 else CONTROL), 2)
        }
}

private fun hex(n: Int, places: Int) = n.toString(16).uppercase().padStart(places, '0')

/** Splits the code of the bank into its start code and up to three fields. The known forms differ in how many places their lengths take. */
private fun fieldsOf(code: String, head: Int, size: Int): List<Field>? {
    var rest = code.drop(head)
    if (code.take(head).toIntOrNull() != rest.length) return null
    fun cut(n: Int) = rest.take(n).also { rest = rest.drop(n) }
    val first = cut(2).toIntOrNull(16) ?: return null
    var control = ""
    var last = first
    while (last and CONTROL > 0) {
        val next = cut(2)
        control += next
        last = next.toIntOrNull(16) ?: return null
    }
    val fields = mutableListOf<Field>()
    var length = first and LENGTH
    while (fields.size < FIELDS) {
        if (rest.length < length) return null
        fields += Field(if (fields.isEmpty()) control else "", cut(length), newer = control.isNotEmpty())
        if (rest.isEmpty()) return fields
        length = (cut(size).toIntOrNull() ?: return null) and LENGTH
    }
    return null
}

/** Doubles every other digit, as on a credit card, only in hex. */
private fun luhn(text: String): Int {
    val sum = text.mapIndexed { i, c -> c.digitToInt(16).let { if (i % 2 == 1) (it * 2).let { n -> n / 10 + n % 10 } else it } }.sum()
    return (10 - sum % 10) % 10
}

/** The code with its lengths and check digits, as a generator expects it, or null for a text that is none. */
fun flickerCode(code: String): String? {
    val fields = fieldsOf(code, 3, 2) ?: fieldsOf(code, 3, 3) ?: fieldsOf(code, 2, 2) ?: return null
    val body = fields.joinToString("") { it.length + it.control + it.inside }
    val whole = hex(body.length / 2 + 1, 2) + body
    return whole + hex(luhn(fields.joinToString("") { it.control + it.inside }), 1) + hex(whole.fold(0) { all, c -> all xor c.digitToInt(16) }, 1)
}

/** Tells the generator where the code begins. */
private const val START = "0FFF"

/** The bars one picture after the other, white where true. The first bar is the clock, the others carry four bits, and of two digits the second goes first. */
fun frames(code: String): List<List<Boolean>> = (START + code).chunked(2).flatMap { listOf(it[1], it[0]) }.flatMap { digit ->
    val bits = listOf(1, 2, 4, 8).map { digit.digitToInt(16) and it > 0 }
    listOf(listOf(true) + bits, listOf(false) + bits)
}
