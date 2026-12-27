package no.pradhan.agentview.nativeapp.finance.portfolio

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ChartPoint
import io.github.anshuman13.tilework.ChartSeries
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.LineChart
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.chartColor
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.finance.BigNumber
import no.pradhan.agentview.nativeapp.finance.ChartRoom
import no.pradhan.agentview.nativeapp.finance.Fact
import no.pradhan.agentview.nativeapp.finance.Facts
import no.pradhan.agentview.nativeapp.finance.FinanceData
import no.pradhan.agentview.nativeapp.finance.FinancePage
import no.pradhan.agentview.nativeapp.finance.HoldingRow
import no.pradhan.agentview.nativeapp.finance.MoneyRow
import no.pradhan.agentview.nativeapp.finance.NotUpdated
import no.pradhan.agentview.nativeapp.finance.PORTFOLIO_PAGES
import no.pradhan.agentview.nativeapp.finance.Periods
import no.pradhan.agentview.nativeapp.finance.SERIES_RANGES
import no.pradhan.agentview.nativeapp.finance.Under
import no.pradhan.agentview.nativeapp.finance.Waiting
import no.pradhan.agentview.nativeapp.finance.dayText
import no.pradhan.agentview.nativeapp.finance.dividendsAndFees
import no.pradhan.agentview.nativeapp.finance.factsMenu
import no.pradhan.agentview.nativeapp.finance.hiddenTab
import no.pradhan.agentview.nativeapp.finance.holdingRows
import no.pradhan.agentview.nativeapp.finance.kroner
import no.pradhan.agentview.nativeapp.finance.localDay
import no.pradhan.agentview.nativeapp.finance.markets.Line
import no.pradhan.agentview.nativeapp.finance.markets.MarketData
import no.pradhan.agentview.nativeapp.finance.markets.percent
import no.pradhan.agentview.nativeapp.finance.markets.portfolioLine
import no.pradhan.agentview.nativeapp.finance.markets.rebased
import no.pradhan.agentview.nativeapp.finance.nokText
import no.pradhan.agentview.nativeapp.finance.periodWords
import no.pradhan.agentview.nativeapp.finance.signedKroner
import no.pradhan.agentview.nativeapp.finance.summary
import no.pradhan.agentview.nativeapp.finance.valueSeries
import no.pradhan.agentview.nativeapp.finance.words
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.Loaded

private const val FIRST = 5
private const val PERCENT = 100

// What the Portfolio tab and its pages read. While mine is false no amount is shown.
internal class PortfolioView(
    val load: Loaded<FinanceData>,
    val market: MarketData?,
    val mine: Boolean,
    val now: Long
)

internal class PortfolioActs(
    val onPage: (FinancePage) -> Unit,
    val onShow: () -> Unit,
    val onStock: (String) -> Unit,
    val onRetry: () -> Unit
)

internal enum class HoldingSort(val label: String) {
    Value("Largest first"),
    Today("Today"),
    Gain("Gain"),
    Name("Name")
}

// How the holdings are listed, kept while the tab is.
@Stable
internal class HoldingList(sort: MutableState<HoldingSort>, all: MutableState<Boolean>) {
    var sort by sort
    var all by all
}

@Composable
internal fun rememberHoldingList(): HoldingList {
    val sort = rememberSaveable { mutableStateOf(HoldingSort.Value) }
    val all = rememberSaveable { mutableStateOf(false) }
    return remember { HoldingList(sort, all) }
}

// The Interactive Brokers portfolio: its value with the line, the holdings, then a row for each page.
internal fun LazyListScope.portfolio(view: PortfolioView, list: HoldingList, acts: PortfolioActs) {
    val data = view.load.data
    if (view.load.error.isNotEmpty() && data != null) item(key = "old") { NotUpdated(acts.onRetry) }
    when {
        data == null -> item(key = "wait") { Waiting("your portfolio", view.load.error, acts.onRetry) }
        data.accounts.isEmpty() -> item(key = "none") { NoHoldings { acts.onPage(FinancePage.Statement) } }
        view.mine -> held(data, view, list, acts)
        else -> hiddenTab("Investments", listOf("Holdings", "Transactions", "Returns"), acts.onShow)
    }
}

private fun LazyListScope.held(data: FinanceData, view: PortfolioView, list: HoldingList, acts: PortfolioActs) {
    item(key = "value") { ValueOverTime(data, view.market, localDay(view.now)) }
    val rows = sortedHoldings(holdingRows(data), view.market, list.sort)
    item(key = "holdings") { HoldingsHead(list.sort) { list.sort = it } }
    val shown = if (list.all) rows else rows.take(FIRST)
    items(shown, key = { "holding:${it.accountId}:${it.symbol.ifEmpty { it.name }}" }) { r ->
        HoldingLine(r, data, view.market, acts.onStock)
    }
    if (shown.size < rows.size) {
        item(key = "holdings-more") {
            MoreRow("Show ${rows.size - shown.size} more", { list.all = true }, start = Tokens.listPad)
        }
    }
    item(key = "rows") {
        val pages = PORTFOLIO_PAGES.filter {
            it != FinancePage.Dividends || dividendsAndFees(data).years.isNotEmpty()
        }
        Facts(pages.map { p -> Fact(p.title, onClick = { acts.onPage(p) }) })
    }
}

@Composable
private fun NoHoldings(onStatement: () -> Unit) = EmptyState(
    "No holdings yet",
    hint = "They come with the daily sync, or from a statement.",
    small = false,
    action = { Button("Upload a statement", onStatement, variant = ButtonVariant.Filled) }
)

internal fun dayOf(market: MarketData?, symbol: String): Double? = market?.quotes?.get(symbol)?.dayPct

// Unknown numbers come last.
internal fun sortedHoldings(rows: List<HoldingRow>, market: MarketData?, sort: HoldingSort): List<HoldingRow> =
    when (sort) {
        HoldingSort.Value -> rows.sortedByDescending { it.valueNok ?: Double.NEGATIVE_INFINITY }
        HoldingSort.Gain -> rows.sortedByDescending { it.gainNok ?: Double.NEGATIVE_INFINITY }
        HoldingSort.Today -> rows.sortedByDescending { dayOf(market, it.symbol) ?: Double.NEGATIVE_INFINITY }
        HoldingSort.Name -> rows.sortedBy { it.name.ifEmpty { it.symbol }.lowercase() }
    }

// What the holdings gained or lost on the newest day of their prices, over those with a quote of it.
private fun todayChange(rows: List<HoldingRow>, market: MarketData?): Pair<Double, String>? {
    val moved = rows.mapNotNull { r ->
        val q = market?.quotes?.get(r.symbol)
        val rate = if (r.valueNok != null && r.valueLocal != 0.0) r.valueNok / r.valueLocal else null
        if (q?.dayAbs == null || rate == null) null else localDay(q.at) to q.dayAbs * r.quantity * rate
    }
    val day = moved.maxOfOrNull { it.first } ?: return null
    return moved.filter { it.first == day }.sumOf { it.second } to day
}

@Composable
private fun ValueOverTime(data: FinanceData, market: MarketData?, today: String) {
    var range by rememberSaveable { mutableStateOf("1Y") }
    val s = remember(data) { summary(data) }
    val values = remember(data.snapshots, range, today) { valueSeries(data.snapshots, range, today) }
    val returned = remember(values) {
        val own = Line("", portfolioLine(data.snapshots, values, range, today).points)
        val line = rebased(listOf(own), range, today).first().points
        if (line.size < 2) null else line.last().close - PERCENT
    }
    val now = remember(data, market) { todayChange(holdingRows(data), market) }
    val period = periodWords(range, values.firstOrNull()?.day, today)
    val day = now?.second?.let { if (it == today) "today" else "on ${dayText(it, today)}" }
    val line = words(
        returned?.let(::percent).orEmpty() to true,
        (if (returned == null) "" else if (now == null) period else "$period,") to false,
        now?.first?.let(::signedKroner).orEmpty() to true,
        day.orEmpty() to false,
        strong = palette.fg
    )
    Column {
        BigNumber(nokText(s.totalNok), line, s.note.ifEmpty { null })
        ChartRoom {
            LineChart(
                listOf(
                    ChartSeries("value", color = chartColor(0), points = values.map { ChartPoint(it.day, it.valueNok) })
                ),
                ::nokText,
                "Total value in NOK, $range",
                area = true
            )
        }
        Periods(SERIES_RANGES, range) { range = it }
    }
}

@Composable
private fun HoldingsHead(sort: HoldingSort, onSort: (HoldingSort) -> Unit) = Row(
    Modifier.fillMaxWidth().padding(end = Tokens.listPad),
    verticalAlignment = Alignment.CenterVertically
) {
    var open by remember { mutableStateOf(false) }
    Box(Modifier.weight(1f)) { GroupName("Holdings", true, Tokens.listPad) }
    Box {
        Button(sort.label, { open = true }, variant = ButtonVariant.Plain, size = ButtonSize.Sm)
        Menu(open, { open = false }, round = true) {
            HoldingSort.entries.forEach { s ->
                MenuItem(s.label, "", {
                    open = false
                    onSort(s)
                }, checked = s == sort)
            }
        }
    }
}

@Composable
internal fun HoldingLine(r: HoldingRow, data: FinanceData, market: MarketData?, onStock: (String) -> Unit) {
    val account = data.accounts.firstOrNull { it.id == r.accountId }?.let { it.name.ifEmpty { it.id } }
    val day = dayOf(market, r.symbol)
    MoneyRow(
        r.name.ifEmpty { r.symbol },
        if (data.accounts.size > 1) account else r.symbol.takeIf { r.name.isNotEmpty() },
        r.valueNok?.let(::kroner) ?: money(r.valueLocal, r.currency),
        day?.let { Under(percent(it), it) },
        menu = factsMenu(
            r.symbol.takeIf { r.name.isNotEmpty() },
            "${qty(r.quantity)} held",
            r.costNok?.let { "Cost ${nokText(it)}" },
            r.gainNok?.let { g -> "Gain ${signedKroner(g)}${r.gainPct?.let { ", ${percent(it)}" }.orEmpty()}" },
            r.weight?.let { "${Math.round(it * PERCENT)}% of the portfolio" }
        ),
        onClick = r.symbol.takeIf { it.isNotEmpty() }?.let { s -> { onStock(s) } }
    )
}
