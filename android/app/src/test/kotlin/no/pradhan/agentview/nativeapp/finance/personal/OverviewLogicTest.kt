package no.pradhan.agentview.nativeapp.finance.personal

import no.pradhan.agentview.nativeapp.finance.markets.WorldRow
import no.pradhan.agentview.nativeapp.finance.markets.WorldSection
import no.pradhan.agentview.nativeapp.finance.markets.indexRows
import no.pradhan.agentview.nativeapp.finance.periodWords
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

private const val TODAY = "2026-12-22"

// What Overview and Markets put first, and when a change may be shown.
class OverviewLogicTest {
    private fun stored(day: String, total: Double) = NetWorthSnapshot(day, 0.0, 0.0, 0.0, 0.0, total)

    @Test fun aPeriodThatStartsLaterSaysSince() {
        assertEquals("in the past year", periodWords("1Y", "2025-01-02", TODAY))
        assertEquals("since 2 Dec", periodWords("1Y", "2026-12-02", TODAY))
        assertEquals("since 30 Nov 2025", periodWords("All", "2025-11-30", TODAY))
    }

    @Test fun aLoanEndsWithItsTermAndSoonerWithMore() {
        val m = Mortgage(balance = 3_000_000.0, ratePct = 5.0, termYears = 25.0)
        val now = loan(m)!!
        assertEquals(mortgageSplit(m).payment!!, now.payment, 1.0)
        assertEquals(300, now.months)
        assertEquals(0.0, now.left.last(), 0.0)
        val more = loan(m, extra = 2000.0)!!
        assertTrue(more.months < now.months && more.interest < now.interest)
        assertEquals(300, loan(m, otherRate = 4.0)!!.months)
        assertNull(loan(m.copy(termYears = null)))
    }

    @Test fun theLineEndsInTheNumberOverIt() {
        val line = worthLine(listOf(stored(TODAY, 1.0), stored("2026-12-02", 500.0)), 900.0, TODAY)
        assertEquals(listOf("2026-12-02" to 500.0, TODAY to 900.0), line.map { it.day to it.value })
    }

    @Test fun aDebtHasNoPlaceInTheBar() {
        val data = PersonalData(
            mortgage = Mortgage(propertyValue = 100.0, balance = 150.0),
            cash = listOf(CashAccount("c1", balance = 75.0))
        )
        val page = PersonalPage(data, investments = 25.0)
        assertEquals(mapOf(WorthPart.Cash to 0.75f, WorthPart.Investments to 0.25f), worthShares(page))
        assertEquals(-50.0, WorthPart.Home.value(page))
        assertNull(WorthPart.Pension.value(page))
    }

    private fun index(key: String, last: Double? = 1.0) =
        WorldRow(key, status = if (last == null) "unavailable" else "ok", last = last)

    @Test fun indexesStartWithOneFromEachRegion() {
        val regions = listOf(
            WorldSection(listOf(index("us1", null), index("us2"), index("us3"))),
            WorldSection(listOf(index("asia1", null))),
            WorldSection(listOf(index("eu1"), index("eu2"), index("us3")))
        )
        assertEquals(listOf("us2", "eu1", "us3", "eu2", "us1", "asia1"), indexRows(regions).map { it.key })
    }
}
