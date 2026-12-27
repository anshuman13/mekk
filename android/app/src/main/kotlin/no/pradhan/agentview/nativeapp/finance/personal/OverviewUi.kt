package no.pradhan.agentview.nativeapp.finance.personal

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import io.github.anshuman13.tilework.BarPart
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ChartPoint
import io.github.anshuman13.tilework.ChartSeries
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.LineChart
import io.github.anshuman13.tilework.PartBar
import io.github.anshuman13.tilework.Swatch
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.chartColor
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.stateLine
import no.pradhan.agentview.nativeapp.finance.Account
import no.pradhan.agentview.nativeapp.finance.BigNumber
import no.pradhan.agentview.nativeapp.finance.ChartRoom
import no.pradhan.agentview.nativeapp.finance.FinancePage
import no.pradhan.agentview.nativeapp.finance.MoneyRow
import no.pradhan.agentview.nativeapp.finance.NotUpdated
import no.pradhan.agentview.nativeapp.finance.Periods
import no.pradhan.agentview.nativeapp.finance.Waiting
import no.pradhan.agentview.nativeapp.finance.kroner
import no.pradhan.agentview.nativeapp.finance.localDay
import no.pradhan.agentview.nativeapp.finance.longDay
import no.pradhan.agentview.nativeapp.finance.nokText
import no.pradhan.agentview.nativeapp.finance.periodFrom
import no.pradhan.agentview.nativeapp.finance.periodWords
import no.pradhan.agentview.nativeapp.finance.signedKroner
import no.pradhan.agentview.nativeapp.finance.words
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.Loaded

private const val YEAR_CHARS = 4
private val PERIODS = listOf("1M", "3M", "1Y", "All")
private val BAR_ROOM = Modifier.padding(horizontal = Tokens.headPad).padding(top = Tokens.sp10, bottom = Tokens.sp4)

// Where a tap on Overview leads.
internal class OverviewLinks(val onPage: (FinancePage) -> Unit, val onPortfolio: () -> Unit, val onRetry: () -> Unit)

// Your money first: what you own in total and how it moved, its four parts, and what is left over each month.
internal fun LazyListScope.overview(
    load: Loaded<PersonalPage?>,
    accounts: List<Account>,
    today: String,
    links: OverviewLinks
) {
    val page = load.data
    if (page == null) {
        item(key = "wait") { Waiting("your money", load.error, links.onRetry) }
        return
    }
    if (load.error.isNotEmpty()) item(key = "old") { NotUpdated(links.onRetry) }
    if (WorthPart.entries.all { it.value(page) == null }) {
        item(key = "none") {
            EmptyState(
                "Nothing here yet",
                hint = "Start with your home, cash, investments or pension.",
                small = false,
                action = {
                    Button("Add a cash account", { links.onPage(FinancePage.Cash) }, variant = ButtonVariant.Filled)
                }
            )
        }
        return
    }
    item(key = "worth") { Worth(page, accounts, today, links) }
    item(key = "month") { GroupName("Every month", false, Tokens.listPad) }
    items(monthRows(page.data, today), key = { it.page.name }) { r ->
        MoneyRow(r.name, r.line, r.value, onClick = { links.onPage(r.page) })
    }
}

private class MonthLine(val page: FinancePage, val name: String, val line: String?, val value: String)

private fun monthRows(data: PersonalData, today: String): List<MonthLine> {
    val left = budgetSummary(data).surplus
    val newest = incomeTotals(data, today.take(YEAR_CHARS).toInt()).years.firstOrNull()
    val net = newest?.takeIf { yearState(it, data.payslips, today) != YearState.Missing }?.let(::yearNet)
    return listOf(
        MonthLine(
            FinancePage.Budget,
            if (left == null) "Budget" else "Left over",
            "In a usual month".takeIf { left != null },
            left?.let(::kroner) ?: "Add"
        ),
        MonthLine(
            FinancePage.Income,
            "Income",
            newest?.let { "${it.year}, after tax" },
            if (newest == null) "Add" else net?.let(::kroner) ?: "Not known"
        )
    )
}

@Composable
private fun Worth(page: PersonalPage, accounts: List<Account>, today: String, links: OverviewLinks) = Column {
    var range by rememberSaveable { mutableStateOf("1Y") }
    val total = netWorth(page.data, page.investments).total
    val all = remember(page, today) { worthLine(page.data.snapshots, total, today) }
    val line = remember(all, range) { all.filter { it.day >= periodFrom(range, today).orEmpty() } }
    BigNumber(nokText(total), movedWords(line, range, today, palette.fg))
    if (all.size > 1) {
        ChartRoom {
            LineChart(
                listOf(ChartSeries("worth", color = chartColor(0), points = line)),
                ::kroner,
                "Net worth in NOK, $range",
                area = true
            )
        }
        Periods(PERIODS, range) { range = it }
    }
    val shares = worthShares(page)
    if (shares.isNotEmpty()) PartBar(shares.map { (p, share) -> BarPart(chartColor(p.hue), share) }, BAR_ROOM)
    val start = page.data.snapshots.firstOrNull { it.day == line.first().day && line.size > 1 }
    val failed = failedSync(accounts)?.let { failedLine(it, today) }
    WorthPart.entries.forEach { p ->
        val old = failed.takeIf { p == WorthPart.Investments }
        PartRow(p, p.value(page), start, old) { p.page?.let(links.onPage) ?: links.onPortfolio() }
    }
}

private fun movedWords(line: List<ChartPoint>, range: String, today: String, strong: Color): AnnotatedString {
    val by = lineChange(line) ?: return words("Net worth" to false, strong = strong)
    val period = periodWords(range, line.first().day, today)
    return words("Net worth," to false, signedKroner(by) to true, period to false, strong = strong)
}

// A part with how it moved since the day in start, or old when its number is from before a failed sync.
@Composable
private fun PartRow(
    part: WorthPart,
    value: Double?,
    start: NetWorthSnapshot?,
    old: AnnotatedString?,
    onClick: () -> Unit
) {
    val change = if (value != null && start != null) signedKroner(value - part.stored(start)) else null
    MoneyRow(
        part.title,
        old ?: change,
        value?.let(::kroner) ?: "Add",
        lead = { Swatch(chartColor(part.hue)) },
        onClick = onClick
    )
}

// The number is still there but old: from when it is.
@Composable
private fun failedLine(account: Account, today: String): AnnotatedString {
    val day = account.updatedAt.takeIf { it > 0 }?.let { longDay(localDay(it), today) }
    return stateLine(if (day == null) "Sync failed" else "From $day", palette.warn)
}
