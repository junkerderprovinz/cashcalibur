package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test

class StatementTest {
    @Before
    fun start() {
        settle()
        speak(Language.German)
    }

    @Test
    fun `a statement is announced with its days`() {
        assertEquals("In der Datei stehen 24 Buchungen vom 1. November 2026 bis zum 22. Dezember 2026.", contents(Statement(24, "2026-11-01", "2026-12-22")))
        assertEquals("In der Datei steht 1 Buchung vom 3. Dezember 2026.", contents(Statement(1, "2026-12-03", "2026-12-03")))
    }

    @Test
    fun `lines nobody can read are not kept quiet`() {
        val seen = Statement(2, "2026-12-03", "2026-12-03", skipped = 1)
        assertEquals("Eine Zeile kann ich nicht lesen, sie fehlt dann.", contents(seen).substringAfter("2026. "))
        assertEquals("3 Zeilen kann ich nicht lesen, sie fehlen dann.", contents(seen.copy(skipped = 3)).substringAfter("2026. "))
    }

    @Test
    fun `the columns go out by their places, with nothing for one that is not in the file`() {
        assertEquals("0,4,2,", inOrder(mapOf(Role.Name to 2, Role.Day to 0, Role.Amount to 4)))
        assertEquals("1,0,3,2", inOrder(mapOf(Role.Day to 1, Role.Amount to 0, Role.Name to 3, Role.Purpose to 2)))
    }

    @Test
    fun `an example comes from the first line that has one`() {
        val table = Table(listOf("a", "b", "c"), listOf(listOf("1", ""), listOf("2", "x", "")))
        assertEquals("x", table.example(1))
        assertNull(table.example(2))
    }
}
