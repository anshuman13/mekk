package no.pradhan.agentview.nativeapp.finance.markets

import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.finance.Fact
import no.pradhan.agentview.nativeapp.finance.Facts
import no.pradhan.agentview.nativeapp.finance.FinancePage
import no.pradhan.agentview.nativeapp.finance.MoneyRow
import no.pradhan.agentview.nativeapp.finance.Under
import no.pradhan.agentview.nativeapp.finance.Waiting
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.Loaded
import java.text.NumberFormat
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

private const val SMALL_PRICE = 10
private const val SMALL_PRICE_DECIMALS = 4
private const val WATCH_ROWS = 5
private const val FEW = 3
private const val MACRO = "Currencies and rates"

// The Markets tab: the first rows of your watchlist, the first index of each region, three macro numbers, and a row
// for each list of stocks. The pages behind them are in WatchlistUi.kt and MarketPages.kt.
private val NB = Locale.forLanguageTag("nb-NO")
private fun fixed(n: Double, d: Int) = NumberFormat.getNumberInstance(NB).apply {
    minimumFractionDigits = d
    maximumFractionDigits = d
}.format(n)
internal fun priceNumber(n: Double): String = fixed(n, if (Math.abs(n) < SMALL_PRICE) SMALL_PRICE_DECIMALS else 2)
internal fun percent(n: Double?): String = if (n == null) "-" else "${if (n > 0) "+" else ""}${fixed(n, 2)}%"
internal fun lastPrice(r: WorldRow): String =
    r.last?.let { if (r.kind == "rate") "${fixed(it, 2)}%" else priceNumber(it) } ?: "-"
internal fun marketsTime(
    t: Long
) = Instant.ofEpochMilli(
    t
).atZone(ZoneId.systemDefault()).format(DateTimeFormatter.ofPattern("d MMM HH:mm", Locale.ENGLISH))

// What a tap on the markets does. onHint shows a short notice, such as why a number is missing.
internal class MarketActs(
    val onOpen: (String) -> Unit,
    val onPage: (FinancePage) -> Unit,
    val onHint: (String) -> Unit,
    val onRetry: () -> Unit
)

@Composable
internal fun MarketsTab(world: Loaded<WorldView>, market: Loaded<MarketData>, acts: MarketActs) =
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
        if (world.data == null && market.data == null) {
            val error = if (world.busy || market.busy) "" else world.error.ifEmpty { market.error }
            item(key = "wait") { Waiting("the markets", error, acts.onRetry) }
            return@LazyColumn
        }
        val troubles = marketTroubles(world, market)
        if (troubles.isNotEmpty()) {
            item(key = "troubles") {
                val hint = { acts.onHint(troubles.joinToString("\n")) }
                MoreRow("Some prices are not updated", hint, start = Tokens.listPad)
            }
        }
        market.data?.let { watchGroup(it, acts) }
        world.data?.let { w ->
            priceGroup("Indexes", indexRows(w.regions).take(FEW), acts) { acts.onPage(FinancePage.Indexes) }
            priceGroup(MACRO, pricedFirst(w.macro.rows).take(FEW), acts) { acts.onPage(FinancePage.Rates) }
            item(key = "lists") {
                val pages = listOf(FinancePage.Companies, FinancePage.Movers, FinancePage.Sectors)
                val shown = pages.filter { w.section(it).rows.isNotEmpty() }
                Facts(shown.map { p -> Fact(p.title, onClick = { acts.onPage(p) }) })
                marketsAsOf(w)?.let { HintLine("Prices from ${marketsTime(it)}") }
            }
        }
    }

private fun LazyListScope.watchGroup(market: MarketData, acts: MarketActs) {
    val rows = watchRows(market, WATCH_SORTS[0])
    item(key = "watch") { GroupName("Watchlist", true, Tokens.listPad) }
    items(rows.take(WATCH_ROWS), key = { "watch:${it.symbol}" }) { WatchLine(it, market, acts.onOpen) }
    val more = if (rows.isEmpty()) "Add a stock" else "All ${rows.size}"
    item(key = "watch-more") { MoreRow(more, { acts.onPage(FinancePage.Watchlist) }, start = Tokens.listPad) }
}

@Composable
internal fun WatchLine(
    r: WatchRow,
    market: MarketData,
    onOpen: (String) -> Unit,
    line: String? = null,
    menu: (@Composable ColumnScope.(dismiss: () -> Unit) -> Unit)? = null
) {
    val currency = market.watchlist.firstOrNull { it.symbol == r.symbol }?.currency.orEmpty()
    MoneyRow(
        r.name.ifEmpty { r.symbol },
        line ?: r.symbol.takeIf { r.name.isNotEmpty() },
        r.last?.let { "${priceNumber(it)} $currency".trim() } ?: "No price yet",
        r.dayPct?.let { Under(percent(it), it) },
        menu = menu,
        dots = menu != null && r.source != "holding",
        onClick = { onOpen(r.symbol) }
    )
}

private fun LazyListScope.priceGroup(label: String, rows: List<WorldRow>, acts: MarketActs, onAll: () -> Unit) {
    if (rows.isEmpty()) return
    item(key = "group:$label") { GroupName(label, false, Tokens.listPad) }
    items(rows, key = { "$label:${it.key}" }) { WorldLine(it, acts.onOpen) }
    item(key = "all:$label") { MoreRow("All ${label.lowercase()}", onAll, start = Tokens.listPad) }
}

// An index, a currency or a rate with how it moved today, or why there is no number.
@Composable
internal fun WorldLine(r: WorldRow, onOpen: (String) -> Unit, line: String? = null) {
    val has = hasPrice(r)
    MoneyRow(
        r.name.ifEmpty { r.symbol },
        line ?: if (has) priceTags(r) else noPrice(r),
        if (has) lastPrice(r) else "No data",
        r.changes.day?.takeIf { has }?.let { Under(percent(it), it) },
        onClick = { onOpen(r.key) }
    )
}
