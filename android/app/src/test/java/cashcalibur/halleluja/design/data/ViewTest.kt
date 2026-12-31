package cashcalibur.halleluja.design.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ViewTest {
    private val view = View()

    @Test
    fun `a tab is one step away from the overview`() {
        view.go(Page.Bookings)
        view.go(Page.Contracts)
        assertEquals(listOf(Page.Overview, Page.Contracts), view.stops.map { it.spot.page })
        assertTrue(view.back())
        assertEquals(Page.Overview, view.here.page)
        assertFalse(view.back())
    }

    @Test
    fun `the search belongs to the tab it was opened from`() {
        view.go(Page.Accounts)
        view.go(Page.Search)
        assertEquals(Page.Accounts, view.tab)
        view.go(Page.Settings)
        assertEquals(Page.Overview, view.tab)
    }

    @Test
    fun `tabs slide sideways and pages below them come in and go out`() {
        val ways = buildList {
            view.go(Page.Contracts); add(view.way)
            view.go(Page.Bookings); add(view.way)
            view.go(Page.Category, "Wohnen"); add(view.way)
            view.back(); add(view.way)
        }
        assertEquals(listOf(Way.Next, Way.Prev, Way.In, Way.Out), ways)
    }

    @Test
    fun `a page that is left takes its marks and its window along`() {
        view.picked = setOf("1")
        view.sheet = Sheet.KiConnect()
        view.go(Page.Insights)
        assertEquals(emptySet<String>() to null, view.picked to view.sheet)
    }

    @Test
    fun `every page finds its way to a tab`() {
        for (page in Page.entries) {
            view.go(page)
            assertTrue(view.tab in Page.TABS)
        }
    }
}
