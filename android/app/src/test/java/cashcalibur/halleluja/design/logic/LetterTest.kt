package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Papers
import cashcalibur.halleluja.design.data.Sender
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

class LetterTest {
    @Before
    fun english() {
        settle()
        speak(Language.English)
    }

    private val phone = Contract("1", "Phone", 2000, notice = "1 Monat zum Jahresende")

    @Test
    fun `a letter names both sides, the numbers and the day the contract ends`() {
        val papers = Papers(number = " V-77 ", company = "Tele Ltd", street = "Main Street 1", town = "12345 Town")
        assertEquals(
            """
            Ada Lind
            Side Street 2
            54321 Village

            Tele Ltd
            Main Street 1
            12345 Town

            24 December 2026

            Cancellation of Phone
            Customer number 4711, Contract number V-77

            Dear Sir or Madam,

            I am writing to cancel my contract with effect from 31 December 2027, or failing that from the earliest possible date.

            Please confirm in writing that you have received this cancellation and when the contract ends.

            Yours faithfully,
            Ada Lind
            """.trimIndent(),
            letterFor(phone.copy(papers = papers), Sender("Ada Lind ", "Side Street 2", "54321 Village"), "4711"),
        )
    }

    @Test
    fun `what nobody filled in leaves no gap in the letter`() {
        assertEquals(
            """
            Your name

            24 December 2026

            Cancellation of Phone

            Dear Sir or Madam,

            I am writing to cancel my contract with effect from the earliest possible date.

            Please confirm in writing that you have received this cancellation and when the contract ends.

            Yours faithfully,
            Your name
            """.trimIndent(),
            letterFor(phone.copy(notice = ""), Sender(), " "),
        )
    }
}
