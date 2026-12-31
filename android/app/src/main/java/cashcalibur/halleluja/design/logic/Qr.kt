package cashcalibur.halleluja.design.logic

import kotlin.math.abs
import kotlin.math.max

/** The dark modules of a QR code, by row and then by column. */
typealias Modules = Array<BooleanArray>

/** Draws [text] as a QR code of the medium level, which a camera still reads with a seventh of it covered. */
fun qrOf(text: String): Modules {
    val bytes = text.encodeToByteArray()
    val version = (1..BLOCKS.lastIndex).firstOrNull { 4 + lengthBits(it) + bytes.size * 8 <= dataBytes(it) * 8 } ?: throw IllegalArgumentException("Too long for a QR code: ${bytes.size} bytes")
    return Qr(version, withRepair(version, packed(version, bytes))).best()
}

// How many blocks the bytes of each version are split into at the medium level, and how many bytes repair each block.
private val BLOCKS = intArrayOf(0, 1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10)
private val REPAIR = intArrayOf(0, 10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24)

private fun sizeOf(version: Int) = version * 4 + 17
private fun lengthBits(version: Int) = if (version < 10) 8 else 16

private fun marks(version: Int): List<Int> {
    if (version == 1) return emptyList()
    val count = version / 7 + 2
    val step = (version * 4 + 4 + count * 2 - 3) / (count * 2 - 2) * 2
    return listOf(6) + List(count - 1) { sizeOf(version) - 7 - it * step }.reversed()
}

private fun allBytes(version: Int): Int {
    val count = marks(version).size
    val whole = (16 * version + 128) * version + 64
    val marked = if (count == 0) 0 else (25 * count - 10) * count - 55
    return (whole - marked - if (version < 7) 0 else 36) / 8
}

private fun dataBytes(version: Int) = allBytes(version) - BLOCKS[version] * REPAIR[version]

private fun packed(version: Int, bytes: ByteArray): IntArray {
    val bits = ArrayList<Boolean>()
    fun put(value: Int, length: Int) {
        for (i in length - 1 downTo 0) bits += value shr i and 1 == 1
    }
    val room = dataBytes(version)
    put(BYTE_MODE, 4)
    put(bytes.size, lengthBits(version))
    for (b in bytes) put(b.toInt() and 0xFF, 8)
    put(0, minOf(4, room * 8 - bits.size))
    put(0, (8 - bits.size % 8) % 8)
    val filled = bits.size / 8
    return IntArray(room) { i -> if (i < filled) (0..7).fold(0) { all, j -> all shl 1 or if (bits[i * 8 + j]) 1 else 0 } else if ((i - filled) % 2 == 0) 0xEC else 0x11 }
}

private const val BYTE_MODE = 4

/** Multiplies in the field of 256 elements that the repair bytes are reckoned in. */
private fun times(a: Int, b: Int): Int = (7 downTo 0).fold(0) { z, i -> z shl 1 xor (z shr 7) * 0x11D xor (b shr i and 1) * a }

private fun divisor(degree: Int): IntArray {
    val all = IntArray(degree).also { it[degree - 1] = 1 }
    var root = 1
    repeat(degree) {
        for (j in all.indices) all[j] = times(all[j], root) xor if (j + 1 < degree) all[j + 1] else 0
        root = times(root, 2)
    }
    return all
}

private fun repairOf(data: IntArray, by: IntArray): IntArray {
    val rest = IntArray(by.size)
    for (b in data) {
        val factor = b xor rest[0]
        rest.copyInto(rest, 0, 1)
        rest[rest.lastIndex] = 0
        for (i in rest.indices) rest[i] = rest[i] xor times(by[i], factor)
    }
    return rest
}

/** Splits [data] into its blocks, gives each its repair bytes and takes turns between them, so a stain hits a little of each. */
private fun withRepair(version: Int, data: IntArray): IntArray {
    val count = BLOCKS[version]
    val short = data.size / count
    val shortOnes = count - data.size % count
    val by = divisor(REPAIR[version])
    var at = 0
    val blocks = List(count) { i ->
        val size = if (i < shortOnes) short else short + 1
        data.copyOfRange(at, at + size).also { at += size }
    }
    val repairs = blocks.map { repairOf(it, by) }
    return ((0..short).flatMap { i -> blocks.mapNotNull { it.getOrNull(i) } } + by.indices.flatMap { i -> repairs.map { it[i] } }).toIntArray()
}

private class Qr(private val version: Int, private val bytes: IntArray) {
    private val size = sizeOf(version)
    private val dark = Array(size) { BooleanArray(size) }

    /** The modules that belong to the pattern itself. Neither the data nor a mask touches them. */
    private val fixed = Array(size) { BooleanArray(size) }

    init {
        for (i in 0 until size) {
            fix(6, i, i % 2 == 0)
            fix(i, 6, i % 2 == 0)
        }
        for ((x, y) in listOf(3 to 3, size - 4 to 3, 3 to size - 4)) corner(x, y)
        val marks = marks(version)
        for (x in marks) for (y in marks) if (listOf(x to y, y to x).none { it == 6 to 6 || it == 6 to size - 7 }) mark(x, y)
        format(0)
        if (version >= 7) versionBits()
        fill()
    }

    private fun fix(x: Int, y: Int, on: Boolean) {
        dark[y][x] = on
        fixed[y][x] = true
    }

    private fun corner(x: Int, y: Int) {
        for (dy in -4..4) for (dx in -4..4) {
            val far = max(abs(dx), abs(dy))
            if (x + dx in 0 until size && y + dy in 0 until size) fix(x + dx, y + dy, far != 2 && far != 4)
        }
    }

    private fun mark(x: Int, y: Int) {
        for (dy in -2..2) for (dx in -2..2) fix(x + dx, y + dy, max(abs(dx), abs(dy)) != 1)
    }

    private fun format(mask: Int) {
        val rest = (0 until 10).fold(mask) { r, _ -> r shl 1 xor (r shr 9) * 0x537 }
        val bits = (mask shl 10 or rest) xor 0x5412
        fun on(i: Int) = bits shr i and 1 == 1
        for (i in 0..5) fix(8, i, on(i))
        fix(8, 7, on(6))
        fix(8, 8, on(7))
        fix(7, 8, on(8))
        for (i in 9..14) fix(14 - i, 8, on(i))
        for (i in 0..7) fix(size - 1 - i, 8, on(i))
        for (i in 8..14) fix(8, size - 15 + i, on(i))
        fix(8, size - 8, true)
    }

    private fun versionBits() {
        val rest = (0 until 12).fold(version) { r, _ -> r shl 1 xor (r shr 11) * 0x1F25 }
        val bits = version shl 12 or rest
        for (i in 0 until 18) {
            val on = bits shr i and 1 == 1
            fix(size - 11 + i % 3, i / 3, on)
            fix(i / 3, size - 11 + i % 3, on)
        }
    }

    /** Lays the data out in columns of two, up and down in turns from the right. */
    private fun fill() {
        var i = 0
        for (right in (size - 1 downTo 8 step 2) + (5 downTo 1 step 2)) {
            val up = right + 1 and 2 == 0
            for (step in 0 until size) for (x in listOf(right, right - 1)) {
                val y = if (up) size - 1 - step else step
                if (fixed[y][x] || i >= bytes.size * 8) continue
                dark[y][x] = bytes[i / 8] shr 7 - i % 8 and 1 == 1
                i++
            }
        }
    }

    private fun flip(mask: Int) {
        for (y in 0 until size) for (x in 0 until size) {
            val hit = when (mask) {
                0 -> (x + y) % 2
                1 -> y % 2
                2 -> x % 3
                3 -> (x + y) % 3
                4 -> (x / 3 + y / 2) % 2
                5 -> x * y % 2 + x * y % 3
                6 -> (x * y % 2 + x * y % 3) % 2
                else -> ((x + y) % 2 + x * y % 3) % 2
            } == 0
            if (hit && !fixed[y][x]) dark[y][x] = !dark[y][x]
        }
    }

    /** The code under the mask that leaves the fewest patterns a camera could trip over. */
    fun best(): Modules {
        val mask = (0..7).minBy {
            flip(it)
            format(it)
            penalty().also { _ -> flip(it) }
        }
        flip(mask)
        format(mask)
        return dark
    }

    private fun penalty(): Int {
        val lines = dark.asList() + List(size) { x -> BooleanArray(size) { y -> dark[y][x] } }
        val squares = (0 until size - 1).sumOf { y -> (0 until size - 1).count { x -> dark[y][x] == dark[y][x + 1] && dark[y][x] == dark[y + 1][x] && dark[y][x] == dark[y + 1][x + 1] } }
        val all = size * size
        val uneven = (abs(dark.sumOf { row -> row.count { it } } * 20 - all * 10) + all - 1) / all - 1
        return lines.sumOf(::penalty) + squares * 3 + uneven * 10
    }

    private fun penalty(line: BooleanArray): Int {
        // Light and dark take turns, and the edge around the code counts as light.
        val runs = mutableListOf(0)
        var on = false
        for (module in line) if (module == on) runs[runs.lastIndex]++ else { runs += 1; on = module }
        if (on) runs += 0
        val long = runs.filter { it >= 5 }.sumOf { it - 2 }
        runs[0] += size
        runs[runs.lastIndex] += size
        val corners = (1..runs.size - 6 step 2).sumOf { i ->
            val n = runs[i]
            val (before, after) = runs[i - 1] to runs[i + 5]
            if (runs.subList(i, i + 5) != listOf(n, n, n * 3, n, n)) 0 else listOf(before >= n * 4 && after >= n, after >= n * 4 && before >= n).count { it }
        }
        return long + corners * 40
    }
}
