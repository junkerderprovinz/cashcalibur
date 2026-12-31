package cashcalibur.halleluja.design.words

import cashcalibur.halleluja.design.asset
import cashcalibur.halleluja.design.data.Removed
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.speak
import java.io.File
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Test

private const val LITERAL = """"((?:[^"\\]|\\.)*)""""
private val SAID = Regex("""\bt\(\s*$LITERAL""")
private val COUNTED = Regex("""\bplural\([^"]*$LITERAL,\s*$LITERAL""")
private val CHOSEN = Regex("""\bt\(if \([^"]*\) $LITERAL else $LITERAL""")
private val PLACE = Regex("""\{\w+\}""")

class WordsTest {
    private val german = (table("de.json") + table("app-de.json"))
    private val sentences = File("src/main/java").walk().filter { it.extension == "kt" }.flatMap { file ->
        val text = file.readText()
        listOf(SAID, COUNTED, CHOSEN).flatMap { it.findAll(text) }.flatMap { it.groupValues.drop(1) }
    }.map { it.replace("\\\"", "\"") }.toSet()

    private fun table(name: String) = Json.decodeFromString<Map<String, String>>(asset(name))

    @Test
    fun `every sentence of the app has a German one`() {
        assertEquals(emptyList<String>(), sentences.filter { it !in german })
    }

    @Test
    fun `a sentence of the app alone is said somewhere and not in the web interface`() {
        val own = table("app-de.json").keys
        assertEquals(emptyList<String>(), own.filter { it !in sentences || it in table("de.json") })
    }

    @Test
    fun `a translation keeps the places of its sentence`() {
        fun places(text: String) = PLACE.findAll(text).map { it.value }.toSet()
        assertEquals(emptyList<String>(), table("app-de.json").filter { (en, de) -> places(en) != places(de) }.keys.toList())
    }

    @Test
    fun `a part after the bar is never shown`() {
        speak(Language.English)
        assertEquals("this year", t("this year|in the widget"))
        assertEquals(listOf("Hello ", "name", ""), parts("Hello {name}"))
    }

    @Test
    fun `values go into their places`() {
        speak(Language.German)
        assertEquals("im Mai", t("in {month}", "month" to "Mai"))
        speak(Language.English)
        assertEquals("1 transaction", plural(1, "1 transaction", "{n} transactions"))
        assertEquals("1,200 transactions", plural(1200, "1 transaction", "{n} transactions"))
    }

    @Test
    fun `a stored name is found by its German and its English form`() {
        speak(Language.English)
        assertEquals("Groceries", named("Lebensmittel"))
        assertEquals(true, means("groceries", "Lebensmittel") && means("LEBENSMITTEL", "Lebensmittel"))
        assertEquals("Lebensmittel", kept("Groceries", "Lebensmittel"))
        assertEquals("Food", kept("Food", "Lebensmittel"))
    }

    @Test
    fun `the first known language of the phone wins`() {
        assertEquals(listOf(Language.German, Language.German, Language.English), listOf(Language.of("de-AT"), Language.of("fr", "de"), Language.of("fr", null)))
    }

    @Test
    fun `a refusal of the sign-in says how long to wait`() {
        speak(Language.English)
        assertEquals("Too many tries. You can go on in 30 seconds.", signInSentence(Refused("throttled", retryAfter = 30)))
        assertEquals("The server can't be reached right now.", signInSentence(Refused(Refused.OFFLINE)))
    }

    @Test
    fun `a new password names what went with the old one`() {
        speak(Language.English)
        assertEquals("All other devices are signed out.", afterReset(Removed()))
        assertEquals(
            "All other devices are signed out. Two-factor authentication is off. Your 2 passkeys are deleted. You can set this up again under Settings > Lock.",
            afterReset(Removed(2, true)),
        )
    }
}
