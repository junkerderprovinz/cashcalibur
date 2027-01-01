package cashcalibur.halleluja.design.ui.accounts

import cashcalibur.halleluja.design.words.t

/** An app somebody may have kept their money in before, by the name the server knows it under. */
internal enum class OldApp(val id: String, private val known: String?) {
    Finanzguru("finanzguru", "Finanzguru"),
    Wallet("wallet", "Wallet"),
    Ynab("ynab", "YNAB"),
    MoneyMoney("moneymoney", "MoneyMoney"),
    Outbank("outbank", "Outbank"),
    Monarch("monarch", "Monarch"),
    Securo("securo", "Securo"),
    Firefly("firefly", "Firefly III"),
    Finanzblick("finanzblick", "finanzblick"),
    Lexware("lexware", "FinanzManager"),
    MoneyManager("moneymanager", "Money Manager"),
    Monefy("monefy", "Monefy"),
    Actual("actual", "Actual Budget"),
    Quicken("quicken", "Quicken"),
    Banking4("banking4", "Banking4"),
    GnuCash("gnucash", "GnuCash"),
    OneMoney("onemoney", "1Money"),
    MoneyTracker("moneytracker", "Money Tracker"),
    Cashew("cashew", "Cashew"),
    Sure("sure", "Sure"),
    EzBookkeeping("ezbookkeeping", "ezBookkeeping"),
    Spreadsheet("tabelle", null);

    val title: String get() = known ?: t("Spreadsheet")

    /** How to get the file out of it. Most simply save a CSV under their own name. */
    val said: String
        get() = when (this) {
            Wallet -> t("Save your transactions in Wallet by BudgetBakers as a CSV file, then choose it here.")
            Lexware -> t("Export your transactions in Lexware FinanzManager as a QIF file, then choose it here.")
            MoneyManager -> t("Save your transactions in Money Manager as an Excel file, then choose it here.")
            Actual -> t("Export your data in the settings of Actual Budget as a ZIP file, then choose it here.")
            Quicken -> t("Save your transactions in Quicken to a file with “File”, “File Export” and “QIF File”, then choose it here.")
            Banking4 -> t("Export the transactions of one account in Banking4 as a SUPA file with “Werkzeuge” and “Datenexport”, then choose it here.")
            GnuCash -> t("Find the file in which GnuCash keeps your transactions, then choose it here.")
            OneMoney -> t("Export your transactions in 1Money as a CSV file, then choose it here.")
            MoneyTracker -> t("Export your transactions in Money Tracker as an Excel file, then choose it here.")
            Cashew -> t("Save a file with “Export data file” in the settings of Cashew, then choose it here.")
            Sure -> t("Create a ZIP file under “Exports” in the settings of Sure, then choose it here.")
            EzBookkeeping -> t("Export your data in ezBookkeeping as a CSV file, then choose it here.")
            Spreadsheet -> t("The spreadsheet from Excel, LibreOffice or a CSV file needs at least a date, a name and an amount. Anything else is welcome, but not needed.")
            else -> t("Save your transactions in {app} as a CSV file, then choose it here.", "app" to title)
        }
}
