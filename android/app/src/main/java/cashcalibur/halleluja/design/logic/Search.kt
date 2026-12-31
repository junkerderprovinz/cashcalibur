package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Goal
import cashcalibur.halleluja.design.data.Loan
import cashcalibur.halleluja.design.data.Project
import cashcalibur.halleluja.design.words.bothNames
import cashcalibur.halleluja.design.words.means
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t

/** Something to switch or start on a [page] of the settings. [words] is what else people call it. */
class Setting(val name: String, val page: String, val words: String = "", val allowed: Boolean = true)

/** What the settings can be searched for, with those that are closed to this person. */
private val Books.settings: List<Setting>
    get() {
        val owner = data.person.owner
        val backed = data.backups != null
        return listOf(
            Setting(t("Language"), "allgemein"),
            Setting(t("Notifications"), "allgemein", t("notice alert push reminder")),
            Setting(t("Automatic backup"), "allgemein", t("back up save copy"), backed),
            Setting(t("Export or import a backup"), "allgemein", t("restore recover"), backed),
            Setting(t("Save as a spreadsheet"), "allgemein", t("excel csv export table"), backed),
            Setting(t("Light or dark"), "aussehen", t("brightness design theme mode night oled black")),
            Setting(t("Hide amounts"), "aussehen", t("conceal privacy shake")),
            Setting(t("Colours"), "aussehen", t("accent color palette tone colourful")),
            Setting(t("Corners, light and icons"), "aussehen", t("layout row height labels buttons")),
            Setting(t("Animations"), "aussehen", t("motion movement")),
            Setting(t("Cards on the overview"), "aussehen", t("arrange order sort")),
            Setting(t("Add an account"), "banken", t("connect bank crypto exchange wallet link investment")),
            Setting(t("Edit categories"), "kategorien", t("subcategory create delete")),
            Setting(t("Categorise transactions automatically"), "regeln", t("rule sort")),
            Setting(t("Connect an AI"), "ki", t("assistant artificial intelligence"), owner),
            Setting(t("What the AI does"), "ki", t("assistant read receipt dictate ask question"), owner && data.ki.on),
            Setting(t("Invite someone"), "personen", t("share family flatmate partner"), owner),
            Setting(t("Name and picture"), "personen", t("profile photo avatar character"), data.people.size > 1),
            Setting(t("Widget for the home screen"), "widget"),
            Setting(t("Password"), "sperre", t("change password lock login")),
            Setting(t("Two-factor authentication"), "sperre", t("2fa code authenticator")),
            Setting(t("Passkeys and fingerprint"), "sperre", t("face id touch password sign in login biometric")),
            Setting(t("Signed-in devices"), "sperre", t("sessions sign out log out"), data.locked),
            Setting(t("Encryption"), "sperre", t("key recovery codes"), owner),
            Setting(t("Move from another app"), "daten", t("import finanzguru wallet ynab")),
            Setting(t("Import a bank statement"), "daten", t("import csv file camt mt940 qif ofx")),
            Setting(t("For your tax return"), "daten", t("tax office receipts export")),
            Setting(t("Version and updates"), "info", t("news upgrade release")),
            Setting(t("Help and error reports"), "info", t("github support problem log bug")),
        )
    }

/** A category that fits, or the one of its subcategories that does, under its name on the screen. */
data class CategoryHit(val category: Category, val sub: String?, val name: String)

class Found(
    val accounts: List<Account> = emptyList(),
    val contracts: List<Contract> = emptyList(),
    val loans: List<Loan> = emptyList(),
    val goals: List<Goal> = emptyList(),
    val projects: List<Project> = emptyList(),
    val categories: List<CategoryHit> = emptyList(),
    val settings: List<Setting> = emptyList(),
    val receipts: List<Booking> = emptyList(),
    val bookings: List<Booking> = emptyList(),
) {
    val isEmpty: Boolean get() = listOf(accounts, contracts, loans, goals, projects, categories, settings, receipts, bookings).all { it.isEmpty() }
}

private const val BREAKS = " -(&/"

/** How well a name fits: it begins with the word, a later part of it does, it holds the word, or only something beside the name fits. */
private fun fit(name: String, word: String): Int {
    val low = name.lowercase()
    val at = low.indexOf(word)
    return if (at < 0) 3 else if (at == 0) 0 else if (low[at - 1] in BREAKS) 1 else 2
}

/** Everything a typed word fits, the best first. The list of bookings shows the same ones for it. */
fun Books.found(typed: String): Found {
    val word = typed.trim().lowercase()
    if (word.isEmpty()) return Found()
    fun has(vararg texts: String?) = texts.any { it != null && word in it.lowercase() }
    fun means(stored: String?) = bothNames(stored).any { has(it) }
    fun <T> List<T>.best(name: (T) -> String) = sortedBy { fit(name(it), word) }
    val loans = data.loans.map { it.name }.toSet()
    return Found(
        accounts = data.accounts.filter { means(it.name) || has(it.bank) }.best { it.name }.sortedBy { it.archived },
        contracts = data.contracts.filter { it.name !in loans && (has(it.name) || means(it.category) || means(it.sub) || hasAmount(word, it.amount)) }.best { it.name },
        loans = data.loans.filter { has(it.name) || hasAmount(word, it.pay) }.best { it.name },
        goals = data.goals.filter { has(it.name) }.best { it.name },
        projects = data.projects.filter { has(it.name) }.best { it.name },
        categories = data.categories.flatMap { c ->
            listOf(CategoryHit(c, null, named(c.name))).filter { means(c.name) } + c.subs.filter { means(it.name) }.map { CategoryHit(c, it.name, named(it.name)) }
        }.best { it.name },
        settings = settings.filter { it.allowed && has(it.name, it.words) }.best { it.name },
        receipts = if (has(t("warranty"), t("guarantee"))) data.bookings.filter(::isGuaranteed) else emptyList(),
        bookings = data.bookings.filter { mentions(it, word) },
    )
}

private const val KEPT = 5

/** The words somebody has looked for, with the one that is [typed] at their start. */
fun withLatest(words: List<String>, typed: String): List<String> {
    val word = typed.trim()
    return if (word.isEmpty()) words else (listOf(word) + words.filter { !it.equals(word, ignoreCase = true) }).take(KEPT)
}
