package cashcalibur.halleluja.design.ui

import androidx.compose.runtime.Composable
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.ui.accounts.AccountWindow
import cashcalibur.halleluja.design.ui.accounts.BalanceWindow
import cashcalibur.halleluja.design.ui.accounts.BankWindow
import cashcalibur.halleluja.design.ui.accounts.ConnectWindow
import cashcalibur.halleluja.design.ui.accounts.ImportWindow
import cashcalibur.halleluja.design.ui.accounts.PositionWindow
import cashcalibur.halleluja.design.ui.bookings.AddWindow
import cashcalibur.halleluja.design.ui.bookings.BookingWindow
import cashcalibur.halleluja.design.ui.bookings.BulkWindow
import cashcalibur.halleluja.design.ui.bookings.CategoryWindow
import cashcalibur.halleluja.design.ui.bookings.ComingWindow
import cashcalibur.halleluja.design.ui.bookings.FilterWindow
import cashcalibur.halleluja.design.ui.bookings.FreeWindow
import cashcalibur.halleluja.design.ui.bookings.LimitWindow
import cashcalibur.halleluja.design.ui.bookings.RuleWindow
import cashcalibur.halleluja.design.ui.bookings.SortInWindow
import cashcalibur.halleluja.design.ui.bookings.SuggestionsWindow
import cashcalibur.halleluja.design.ui.contracts.CancelWindow
import cashcalibur.halleluja.design.ui.contracts.ContractWindow
import cashcalibur.halleluja.design.ui.contracts.GoalWindow
import cashcalibur.halleluja.design.ui.contracts.LoanWindow
import cashcalibur.halleluja.design.ui.contracts.NoticeWindow
import cashcalibur.halleluja.design.ui.insights.CollectWindow
import cashcalibur.halleluja.design.ui.insights.KiConnectWindow
import cashcalibur.halleluja.design.ui.insights.KiMonthWindow
import cashcalibur.halleluja.design.ui.insights.ProjectWindow
import cashcalibur.halleluja.design.ui.insights.TaxWindow
import cashcalibur.halleluja.design.ui.overview.CardsWindow
import cashcalibur.halleluja.design.ui.overview.RangeWindow
import cashcalibur.halleluja.design.ui.people.InviteWindow
import cashcalibur.halleluja.design.ui.people.OfferWindow
import cashcalibur.halleluja.design.ui.people.PersonWindow
import cashcalibur.halleluja.design.ui.people.SettleWindow
import cashcalibur.halleluja.design.ui.people.SettledWindow
import cashcalibur.halleluja.design.ui.people.SharedWindow
import cashcalibur.halleluja.design.ui.settings.BackupsWindow
import cashcalibur.halleluja.design.ui.settings.CodesWindow
import cashcalibur.halleluja.design.ui.settings.FactorOffWindow
import cashcalibur.halleluja.design.ui.settings.FactorOnWindow
import cashcalibur.halleluja.design.ui.settings.NewsWindow
import cashcalibur.halleluja.design.ui.settings.PasswordOffWindow
import cashcalibur.halleluja.design.ui.settings.RecoveryCodesWindow
import cashcalibur.halleluja.design.ui.settings.UnlockWindow
import cashcalibur.halleluja.design.ui.settings.WidgetWindow

@Composable
fun SheetFor(sheet: Sheet) {
    when (sheet) {
        Sheet.Free -> FreeWindow()
        is Sheet.Coming -> ComingWindow(sheet.id)
        is Sheet.Add -> AddWindow(sheet.monthly, sheet.account)
        is Sheet.BookingCard -> BookingWindow(sheet.id)
        Sheet.Filter -> FilterWindow()
        Sheet.Bulk -> BulkWindow()
        Sheet.Suggestions -> SuggestionsWindow()
        is Sheet.CategoryEdit -> CategoryWindow(sheet.id, sheet.assign)
        is Sheet.SortIn -> SortInWindow(sheet.id, sheet.hits)
        is Sheet.Limit -> LimitWindow(sheet.id)
        is Sheet.RuleEdit -> RuleWindow(sheet.id)
        is Sheet.Connect -> ConnectWindow(sheet.way, sheet.bank, sheet.landed)
        is Sheet.BankCard -> BankWindow(sheet.id)
        is Sheet.AccountCard -> AccountWindow(sheet.id)
        is Sheet.Balance -> BalanceWindow(sheet.id)
        is Sheet.PositionCard -> PositionWindow(sheet.id)
        Sheet.Import -> ImportWindow()
        is Sheet.ContractCard -> ContractWindow(sheet.id)
        is Sheet.Cancel -> CancelWindow(sheet.id)
        is Sheet.Notice -> NoticeWindow(sheet.id)
        is Sheet.GoalEdit -> GoalWindow(sheet.id, sheet.feed)
        is Sheet.LoanEdit -> LoanWindow(sheet.id)
        Sheet.Range -> RangeWindow()
        is Sheet.KiMonth -> KiMonthWindow(sheet.month)
        is Sheet.KiConnect -> KiConnectWindow(sheet.edit)
        is Sheet.ProjectEdit -> ProjectWindow(sheet.id)
        is Sheet.Collect -> CollectWindow(sheet.id)
        Sheet.Tax -> TaxWindow()
        Sheet.Cards -> CardsWindow()
        Sheet.News -> NewsWindow()
        Sheet.Widget -> WidgetWindow()
        Sheet.Invite -> InviteWindow()
        is Sheet.PersonCard -> PersonWindow(sheet.id)
        is Sheet.OfferCard -> OfferWindow(sheet.id)
        is Sheet.Settle -> SettleWindow(sheet.from, sheet.to)
        is Sheet.Settled -> SettledWindow(sheet.id)
        is Sheet.Shared -> SharedWindow(sheet.id)
        Sheet.Backups -> BackupsWindow()
        is Sheet.Unlock -> UnlockWindow(sheet.from, sheet.isFile)
        is Sheet.Codes -> CodesWindow(sheet.had, sheet.renewable, sheet.renewed)
        is Sheet.RecoveryCodes -> RecoveryCodesWindow(sheet.codes, sheet.signIn, sheet.said)
        Sheet.PasswordOff -> PasswordOffWindow()
        is Sheet.FactorOn -> FactorOnWindow(sheet.key)
        Sheet.FactorOff -> FactorOffWindow()
    }
}
