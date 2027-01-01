package cashcalibur.halleluja.design.ui

import androidx.compose.runtime.Composable
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Spot
import cashcalibur.halleluja.design.ui.accounts.AccountPage
import cashcalibur.halleluja.design.ui.accounts.WealthPage
import cashcalibur.halleluja.design.ui.bookings.BookingsPage
import cashcalibur.halleluja.design.ui.contracts.ContractsPage
import cashcalibur.halleluja.design.ui.contracts.GoalsPage
import cashcalibur.halleluja.design.ui.contracts.LoansPage
import cashcalibur.halleluja.design.ui.insights.AskPage
import cashcalibur.halleluja.design.ui.insights.CategoryPage
import cashcalibur.halleluja.design.ui.insights.InsightsPage
import cashcalibur.halleluja.design.ui.insights.MonthReview
import cashcalibur.halleluja.design.ui.insights.ProjectPage
import cashcalibur.halleluja.design.ui.insights.ProjectsPage
import cashcalibur.halleluja.design.ui.insights.SearchPage
import cashcalibur.halleluja.design.ui.insights.YearReview
import cashcalibur.halleluja.design.ui.overview.OverviewPage
import cashcalibur.halleluja.design.ui.people.PotPage
import cashcalibur.halleluja.design.ui.settings.SettingsPage

@Composable
fun PageFor(spot: Spot) {
    val id = spot.id
    when (spot.page) {
        Page.Overview -> OverviewPage()
        Page.Bookings -> BookingsPage()
        Page.Accounts -> WealthPage()
        Page.Contracts -> ContractsPage()
        Page.Insights -> InsightsPage()
        Page.Account -> AccountPage(id!!)
        Page.Goals -> GoalsPage()
        Page.Loans -> LoansPage()
        Page.Questions -> AskPage()
        Page.Pot -> PotPage()
        Page.Settings -> SettingsPage(id)
        Page.Collections -> if (id == null) ProjectsPage() else ProjectPage(id)
        Page.Review -> if (id == null) YearReview() else MonthReview(id)
        Page.Category -> CategoryPage(id!!)
        Page.Search -> SearchPage()
    }
}
