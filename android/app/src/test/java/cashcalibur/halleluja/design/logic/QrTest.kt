package cashcalibur.halleluja.design.logic

import java.util.zip.CRC32
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class QrTest {
    private fun rows(text: String) = qrOf(text).map { row -> row.joinToString("") { if (it) "#" else "." } }
    private fun sum(text: String) = CRC32().apply { update(rows(text).joinToString("\n").toByteArray()) }.value

    @Test
    fun `a short text becomes a small code`() {
        val expected = listOf(
            "#######.......#.#.#######",
            "#.....#...####.##.#.....#",
            "#.###.#.###.#.##..#.###.#",
            "#.###.#.#.#..###..#.###.#",
            "#.###.#.#.##.#..#.#.###.#",
            "#.....#.#####..##.#.....#",
            "#######.#.#.#.#.#.#######",
            "........#...#............",
            "#.#####...##..##..#####..",
            "##.#...######..##....#.#.",
            "#...###.#..###.###.###.##",
            "..#..#.#.#.##.#.##.##...#",
            "##.##.#...#####..##.#####",
            "#...##.##...#....#...#.#.",
            "#.#...####..#..#.##.#..##",
            "#...##.#...##.##..#.#..#.",
            "#.#..##...#..########.##.",
            "........##.#.#..#...#....",
            "#######...#...#.#.#.#..##",
            "#.....#.###.....#...#....",
            "#.###.#.#....########.#..",
            "#.###.#.####.#.#.####..##",
            "#.###.#.###.#........#..#",
            "#.....#....##.#.##......#",
            "#######.###.###..#..#####",
        )
        assertEquals(expected, rows("otpauth://totp/CashCalibur"))
    }

    @Test
    fun `longer texts are split into blocks and name their version`() {
        val link = "otpauth://totp/CashCalibur:Lina?secret=JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP&issuer=CashCalibur"
        assertEquals(41 to 702873707L, rows(link).size to sum(link))
        assertEquals(69 to 4208972714L, rows("x".repeat(300)).size to sum("x".repeat(300)))
    }

    @Test
    fun `a text no code has room for is turned down`() {
        assertThrows(IllegalArgumentException::class.java) { qrOf("x".repeat(500)) }
    }
}
