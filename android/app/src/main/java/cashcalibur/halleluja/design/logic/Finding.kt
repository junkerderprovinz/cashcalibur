package cashcalibur.halleluja.design.logic

import java.text.Normalizer

private val ACCENTS = Regex("""\p{M}+""")

/** Lower case and without accents, so that a search finds "Café" by "cafe". */
fun plain(s: String): String = Normalizer.normalize(s.lowercase(), Normalizer.Form.NFD).replace(ACCENTS, "")

/** The [words] of a rule with what is still in the field, each of them once. */
fun allWords(words: List<String>, text: String): List<String> =
    (words + text.split(',').map(String::trim).filter(String::isNotEmpty)).distinctBy(String::lowercase)
