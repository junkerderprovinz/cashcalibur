package cashcalibur.halleluja.design.logic

private val APPLICATION = Regex("""^[\da-f]{8}(-[\da-f]{4}){3}-[\da-f]{12}\b""", RegexOption.IGNORE_CASE)

/** Enable Banking names the key file after the application it belongs to. */
fun applicationIn(file: String): String? = APPLICATION.find(file)?.value
