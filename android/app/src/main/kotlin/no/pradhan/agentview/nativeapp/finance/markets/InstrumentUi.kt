package no.pradhan.agentview.nativeapp.finance.markets

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.Tokens
import kotlinx.coroutines.delay
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.finance.Fact
import no.pradhan.agentview.nativeapp.finance.Facts
import no.pradhan.agentview.nativeapp.finance.FinanceData
import no.pradhan.agentview.nativeapp.finance.finance
import no.pradhan.agentview.nativeapp.finance.instrumentText
import no.pradhan.agentview.nativeapp.finance.localDay
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.LocalAway
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.RetryLoad
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import java.text.NumberFormat
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

private const val SMALL_PRICE = 10
private const val SMALL_PRICE_DECIMALS = 4
private const val SYNC_POLL_MS = 5000L

// The detail page of an index, FX pair, rate, commodity, future or crypto: price chart
// over
// up to 10 years and key numbers, no earnings or options.
private val NB = Locale.forLanguageTag("nb-NO")
private fun fixed(n: Double, d: Int) = NumberFormat.getNumberInstance(
    NB
).apply {
    minimumFractionDigits = d
    maximumFractionDigits = d
}.format(n)
private fun num(n: Double) = fixed(n, if (Math.abs(n) < SMALL_PRICE) SMALL_PRICE_DECIMALS else 2)
private fun sign(n: Double) = "${if (n > 0) "+" else ""}${num(n)}"
private fun time(t: Long) = Instant.ofEpochMilli(
    t
).atZone(ZoneId.systemDefault()).format(DateTimeFormatter.ofPattern("d MMM HH:mm", Locale.ENGLISH))
private val LONG_DAY = DateTimeFormatter.ofPattern("d MMM yyyy", Locale.ENGLISH)
private fun longDay(day: String) = runCatching { LocalDate.parse(day).format(LONG_DAY) }.getOrDefault(day)
private const val VIX_KEY = "VIX.CBOE"

@Serializable
data class OpenedName(val name: String? = null)

// GET /api/finance/instrument?key=: `stock` is set when the key is a stock or ETF, which opens the stock page instead.
@Serializable
data class InstrumentPage(
    val key: String,
    val row: WorldRow? = null,
    val opened: OpenedName? = null,
    val quote: WorldQuote? = null,
    val bars: List<Bar> = emptyList(),
    val historyFrom: String? = null,
    val status: String = "pending",
    val reason: String? = null,
    val loading: Boolean = false,
    val stock: JsonElement? = null,
)

fun parseInstrument(body: String): InstrumentPage = protocolJson.decodeFromString(InstrumentPage.serializer(), body)

@Composable
fun DetailScreen(
    hub: Hub,
    symbol: String,
    data: FinanceData,
    mine: Boolean,
    market: MarketData?,
    onWatched: () -> Unit,
    onBack: () -> Unit
) {
    val kind = remember(symbol, market) { detailPage(symbol, market?.watchlist?.map { it.symbol } ?: emptyList()) }
    if (kind == "stock") return StockScreen(hub, symbol, data, mine, onBack, onWatched)
    BackHandler(onBack = onBack)
    val (load, reload) = rememberLoad(
        "instrument",
        symbol
    ) { hub.finance.instrument(symbol) }
    val page = load.data
    if ((kind == null && load.error.isNotEmpty() && page == null) || page?.stock != null) {
        return StockScreen(
            hub,
            symbol,
            data,
            mine,
            onBack,
            onWatched
        )
    }
    if (page?.status != "ok") TellPage { instrumentText(symbol, page, "1Y", localDay(System.currentTimeMillis())) }
    WhileStarted(page) {
        if (page?.loading == true) {
            delay(SYNC_POLL_MS)
            reload()
        }
    }
    val r = page?.row
    val name = r?.name?.takeIf { it.isNotEmpty() } ?: page?.opened?.name ?: symbol
    Column(Modifier.fillMaxSize()) {
        WhereHeader(null, "Markets", onBack) {
            if (page?.status == "ok") RoundMore { close -> ScaleItem(hub, close) }
        }
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
            item(key = "title") {
                LargeTitle(name)
                val tags = listOfNotNull(r?.symbol?.takeIf { it != name }, r?.via, r?.label)
                val line = tags.filter { it.isNotEmpty() }.joinToString(" · ")
                if (line.isNotEmpty()) PageLine(line)
            }
            when {
                page == null -> item(key = "wait") { NoInstrument(symbol, load.error, reload) }
                page.status != "ok" -> item(key = "none") { HintLine(whyNone(page)) }
                else -> item(key = "instrument") { Instrument(hub, page, market) }
            }
        }
    }
}

@Composable
private fun NoInstrument(symbol: String, error: String, onRetry: () -> Unit) {
    if (error.isEmpty()) return Loading("Loading $symbol")
    HintLine(error.takeUnless { LocalAway.current }.orEmpty(), error = true)
    RetryLoad(onRetry, Modifier.padding(horizontal = Tokens.listPad), size = ButtonSize.Sm)
}

private fun whyNone(page: InstrumentPage) = when {
    page.status == "unavailable" -> "No data from IB${page.reason?.let { " ($it)" }.orEmpty()}"
    page.loading -> "Loading history"
    else -> "Not synced yet"
}

@Composable
private fun ScaleItem(hub: Hub, close: () -> Unit) {
    val log by hub.priceScale.log.collectAsStateWithLifecycle()
    MenuItem("Log scale", "graph", {
        close()
        hub.priceScale.set(!log)
    }, checked = log)
}

private fun valueText(page: InstrumentPage): (Double) -> String =
    if (page.row?.kind == "rate") ({ v -> "${fixed(v, 2)}%" }) else ::num

@Composable
private fun Instrument(hub: Hub, page: InstrumentPage, market: MarketData?) = Column {
    var range by rememberSaveable { mutableStateOf("1Y") }
    val log by hub.priceScale.log.collectAsStateWithLifecycle()
    val n = remember(page) { instrumentNumbers(page.input(), System.currentTimeMillis()) }
    val today = localDay(System.currentTimeMillis())
    TellPage { instrumentText(page.key, page, range, today) }
    val series = remember(n, range, today) { priceSeries(n.bars, range, today) }
    val value = valueText(page)
    PriceHead(n.last?.let(value) ?: "-", n.changes.day, n.at, series, range, today)
    if (series.points.isEmpty()) {
        HintLine(if (page.loading) "Loading history" else "No closes stored yet")
    } else {
        val line = PriceLine(page.row?.symbol?.ifEmpty { null } ?: page.key, series.points, range, log)
        PriceHistory(line, value, { range = it }) { hub.priceScale.set(false) }
    }
    n.historyFrom?.let { HintLine("History from ${longDay(it)}") }
    if (page.key == VIX_KEY && market != null) VixTerm(market)
    Facts(instrumentFacts(page, n, value), "Key numbers")
}

private fun instrumentFacts(page: InstrumentPage, n: InstrumentNumbers, value: (Double) -> String): List<Fact> {
    val r = page.row
    val c = n.changes
    val old = if (r?.stale == true && r.day != null) ", quote from ${r.day}" else ""
    val from = listOfNotNull(
        n.fromHighPct?.let { "${percent(it)} from the high" },
        n.fromLowPct?.let { "${percent(it)} from the low" }
    ).joinToString(", ")
    val span = if (n.high52 != null && n.low52 != null) "${value(n.low52)} to ${value(n.high52)}" else "-"
    val moved = listOf(
        "In the past month" to c.m1,
        "This year" to c.ytd,
        "In the past year" to c.y1,
        "In the past 5 years" to c.y5,
        "In the past 10 years" to c.y10
    )
    return listOf(
        Fact("Last day", n.dayAbs?.let(::sign) ?: "-", n.at?.let { "Price from ${time(it)}$old" }, tone = n.dayAbs)
    ) + moved.map { (name, change) -> Fact(name, percent(change), tone = change) } + Fact("In a year", span, from)
}

private fun InstrumentPage.input() = InstrumentInput(key, row, quote, bars, historyFrom)
