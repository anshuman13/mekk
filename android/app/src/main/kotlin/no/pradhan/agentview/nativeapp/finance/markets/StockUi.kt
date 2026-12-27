package no.pradhan.agentview.nativeapp.finance.markets

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ChartMarker
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.Panel
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.askCodex
import no.pradhan.agentview.nativeapp.finance.BigNumber
import no.pradhan.agentview.nativeapp.finance.Fact
import no.pradhan.agentview.nativeapp.finance.Facts
import no.pradhan.agentview.nativeapp.finance.FinanceData
import no.pradhan.agentview.nativeapp.finance.dayText
import no.pradhan.agentview.nativeapp.finance.finance
import no.pradhan.agentview.nativeapp.finance.holdingRows
import no.pradhan.agentview.nativeapp.finance.kroner
import no.pradhan.agentview.nativeapp.finance.localDay
import no.pradhan.agentview.nativeapp.finance.periodWords
import no.pradhan.agentview.nativeapp.finance.portfolio.txnAmount
import no.pradhan.agentview.nativeapp.finance.signedKroner
import no.pradhan.agentview.nativeapp.finance.stockText
import no.pradhan.agentview.nativeapp.finance.tradeGap
import no.pradhan.agentview.nativeapp.finance.words
import no.pradhan.agentview.nativeapp.net.READ_ONLY_SENT
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.LocalAway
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

private const val QTY_DECIMALS = 4
private const val SYNC_POLL_MS = 5000L
private const val LABEL_WEIGHT = 1.4f
private const val PERCENT = 100
private const val TRADES = 5

// The funds Compare offers and the indexes they follow, which have no Compare themselves.
private val NOT_COMPARED = setOf("SPY", "QQQ", "SPX", "NDX")

// One stock's page: its price line with your trades, your position, key numbers, earnings and options.
private val NB = Locale.forLanguageTag("nb-NO")
private val tnum = TextStyle(fontFeatureSettings = "tnum")
private fun num(n: Double): String = NumberFormat.getNumberInstance(NB).apply {
    minimumFractionDigits = 2
    maximumFractionDigits = 2
}.format(n)
private fun sign(n: Double) = "${if (n > 0) "+" else ""}${num(n)}"
private fun plainPct(n: Double?) = if (n == null) "-" else "${num(n)}%"
private fun qty(n: Double) = NumberFormat.getNumberInstance(NB).apply { maximumFractionDigits = QTY_DECIMALS }.format(n)
private val LONG_DAY = DateTimeFormatter.ofPattern("d MMM yyyy", Locale.ENGLISH)
private fun longDay(day: String) = runCatching { LocalDate.parse(day).format(LONG_DAY) }.getOrDefault(day)
internal fun tradeGapNote(
    day: String
) = "Trades before ${longDay(day)} come from a statement"
private fun asOf(
    t: Long
) = Instant.ofEpochMilli(
    t
).atZone(ZoneId.systemDefault()).format(DateTimeFormatter.ofPattern("EEE d MMM HH:mm", Locale.ENGLISH))
private fun time(
    t: Long
) = Instant.ofEpochMilli(
    t
).atZone(ZoneId.systemDefault()).format(DateTimeFormatter.ofPattern("d MMM HH:mm", Locale.ENGLISH))

// What a stock's page shows besides its numbers: whose amounts, the period, and the index beside the price.
private class StockLook(
    val mine: Boolean,
    val data: FinanceData,
    val range: String,
    val log: Boolean,
    val index: String?,
    val closes: List<Bar>,
    val today: String
)

@Composable
fun StockScreen(
    hub: Hub,
    symbol: String,
    data: FinanceData,
    mine: Boolean,
    onBack: () -> Unit,
    onWatched: () -> Unit = {}
) {
    BackHandler(onBack = onBack)
    val (load, reload) = rememberLoad("stock", symbol) { hub.finance.stock(symbol) }
    var range by rememberSaveable { mutableStateOf("1Y") }
    var index by rememberSaveable { mutableStateOf<String?>(null) }
    val log by hub.priceScale.log.collectAsStateWithLifecycle()
    val stock = load.data
    val today = localDay(System.currentTimeMillis())
    TellPage { stockText(symbol, stock, range, today) }
    // A fresh watchlist symbol has no bars until its backfill is done.
    WhileStarted(stock) {
        if (stock != null && stock.bars.isEmpty()) {
            delay(SYNC_POLL_MS)
            reload()
        }
    }
    val closes = rememberCloses(hub, index)
    val look = StockLook(mine, data, range, log, index.takeIf { mine }, closes, today)
    val of = stock?.let { StockOf(symbol, it) }
    val listed = {
        reload()
        onWatched()
    }
    Column(Modifier.fillMaxSize()) {
        WhereHeader(null, "Finance", onBack) {
            if (of != null) RoundMore { close -> StockMenu(hub, of, look, close, { index = it }, listed) }
        }
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
            item(key = "title") { LargeTitle(stock?.entry?.name?.ifEmpty { null } ?: symbol) }
            item(key = "wait") { StockWaits(symbol, load.error, stock != null, reload) }
            if (of != null) item(key = "stock") { StockBody(hub, of, look, { range = it }) { index = null } }
        }
    }
}

// Why the page has nothing to show yet, or shows older numbers.
@Composable
private fun StockWaits(symbol: String, error: String, has: Boolean, onRetry: () -> Unit) {
    if (error.isEmpty()) {
        if (!has) Loading("Loading $symbol")
        return
    }
    HintLine(error.takeUnless { LocalAway.current }.orEmpty(), error = true)
    if (!has) RetryLoad(onRetry, Modifier.padding(horizontal = Tokens.listPad), size = ButtonSize.Sm)
}

private class StockOf(val symbol: String, val page: StockPage) {
    val currency get() = page.entry.currency
    fun numbers(look: StockLook) =
        keyNumbers(symbol, page.quote, if (look.mine) holdingRows(look.data) else emptyList(), page.options)
}

// The closes of the index beside the price, read when it is chosen.
@Composable
private fun rememberCloses(hub: Hub, index: String?): List<Bar> {
    var closes by remember(index) { mutableStateOf(emptyList<Bar>()) }
    LaunchedEffect(index) {
        if (index != null) closes = runCatching { hub.finance.stock(index).bars }.getOrDefault(emptyList())
    }
    return closes
}

@Composable
private fun ColumnScope.StockMenu(
    hub: Hub,
    s: StockOf,
    look: StockLook,
    close: () -> Unit,
    onIndex: (String?) -> Unit,
    onChange: () -> Unit
) {
    val scope = rememberCoroutineScope()
    val item = @Composable { text: String, icon: String, checked: Boolean, run: () -> Unit ->
        MenuItem(text, icon, {
            close()
            run()
        }, checked = checked)
    }
    if (look.mine && s.symbol !in NOT_COMPARED) {
        INDEX_SYMBOLS.forEach { i ->
            val on = look.index == i
            item("Compare with ${indexName(i)}", "graph-line", on) { onIndex(i.takeIf { !on }) }
        }
    }
    item("Log scale", "graph", look.log) { hub.priceScale.set(!look.log) }
    MenuSeparator()
    if (hub.readOnly) return
    val listed = s.page.watched != false
    val change: suspend () -> String = {
        if (!listed) {
            addToWatchlist(hub, s.page.entry)
        } else {
            hub.finance.unwatch(s.symbol).fold(
                { "Removed from the watchlist" },
                { it.message ?: "Could not remove it" }
            )
        }
    }
    item(if (listed) "Remove from the watchlist" else "Add to the watchlist", if (listed) "trash" else "add", false) {
        scope.launch {
            hub.notify(change())
            onChange()
        }
    }
    item("Ask an agent", "comment", false) { hub.askCodex(askOf(s, look), "personal") }
}

private fun askOf(s: StockOf, look: StockLook) = stockAsk(
    s.symbol,
    s.page.entry.name,
    s.numbers(look),
    if (look.mine) look.data.txns else emptyList(),
    s.page.earnings,
    s.page.options,
    s.currency,
    !look.mine
)

@Composable
private fun StockBody(
    hub: Hub,
    s: StockOf,
    look: StockLook,
    onRange: (String) -> Unit,
    onPlain: () -> Unit
) = Column {
    val k = s.numbers(look)
    val unit = if (s.currency.isEmpty()) "" else " ${s.currency}"
    val series = remember(s.page.bars, s.page.quote, look.range, look.today) {
        priceSeries(chartCloses(s.page.bars, s.page.quote, s.currency), look.range, look.today)
    }
    PriceHead(k.last?.let { "${num(it)}$unit" } ?: "-", k.dayPct, k.at, series, look.range, look.today)
    if (s.page.bars.isEmpty()) {
        Loading("Loading 2 years of prices")
    } else {
        val against = look.index?.let { against(series.points, it, look.closes, look.today) }
        val markers = if (look.mine) markersOf(s, look, unit) else emptyList()
        val chart = PriceLine(s.symbol, series.points, look.range, look.log, against, markers)
        PriceHistory(chart, ::num, onRange, onPlain) { hub.priceScale.set(false) }
    }
    k.position?.let { Position(it, s, look) }
    KeyFacts(k, s, look.today)
    if (look.mine) Trades(s, look)
    EarningsText(s.page.earnings)
    var options by remember { mutableStateOf(false) }
    Facts(listOf(Fact("Options", onClick = { options = true })))
    if (options) {
        Sheet({ options = false }, "Options", padded = false) {
            OptionsBlock(hub, s.symbol, s.page.options, optionMarket(s.currency))
        }
    }
}

// The price with today's change and the period's.
@Composable
internal fun PriceHead(price: String, day: Double?, at: Long?, s: PriceSeries, range: String, today: String) {
    val on = at?.let(::localDay)
    val label = if (on == null || on == today) "today" else "on ${dayText(on, today)}"
    val period = s.changePct?.let { "and" to percent(it) }
    val line = words(
        (day?.let(::percent) ?: "") to true,
        (if (day == null) "" else label) to false,
        (if (day == null) "" else period?.first.orEmpty()) to false,
        period?.second.orEmpty() to true,
        (if (period == null) "" else periodWords(range, null, today)) to false,
        strong = palette.fg
    )
    BigNumber(price, line)
}

private fun markersOf(s: StockOf, look: StockLook, unit: String) =
    tradeMarkers(look.data.txns, s.symbol, look.range, look.today).map { m ->
        val did = if (m.kind == "buy") "Bought" else "Sold"
        ChartMarker(m.day, m.kind, "$did ${qty(m.quantity)} at ${num(m.price)}$unit, ${longDay(m.day)}")
    }

@Composable
private fun Position(p: Position, s: StockOf, look: StockLook) {
    val rows = holdingRows(look.data).filter { it.symbol == s.symbol }
    val weight = rows.mapNotNull { it.weight }.sum().takeIf { it > 0 }
    val of = weight?.let { ", ${Math.round(it * PERCENT)}% of the portfolio" }.orEmpty()
    // What was paid for a share on average, in kroner.
    val cost = rows.mapNotNull { it.costNok }.sum().takeIf { it > 0 && p.quantity != 0.0 }
    val bought = cost?.let { "Bought at ${num(it / p.quantity)} kr on average" }
    Facts(
        listOfNotNull(
            Fact("Value", p.valueNok?.let(::kroner) ?: "-", "${qty(p.quantity)} shares$of"),
            p.gainNok?.let { g ->
                val line = listOfNotNull(bought, p.gainPct?.let(::percent)).joinToString(", ")
                Fact("Gain", signedKroner(g), line, tone = g)
            }
        ),
        "My position"
    )
}

@Composable
private fun KeyFacts(k: KeyNumbers, s: StockOf, today: String) {
    val span = if (k.high52 != null && k.low52 != null) "${num(k.low52)} to ${num(k.high52)}" else null
    val from = listOfNotNull(
        k.fromHighPct?.let { "${percent(it)} from the high" },
        k.fromLowPct?.let { "${percent(it)} from the low" }
    ).joinToString(", ")
    val late = k.at?.let { if (quoteSession(it, s.currency) == "after hours") ", after hours" else "" }.orEmpty()
    val next = s.page.earnings?.nextDate?.takeIf { it >= today }
    val volatility = if (k.ivFromOptions) "Volatility from options" else "Implied volatility"
    Facts(
        listOfNotNull(
            Fact(
                "Last day",
                k.dayAbs?.let(::sign) ?: "-",
                k.at?.let { "Price from ${time(it)}$late" },
                tone = k.dayAbs
            ),
            Fact("This year", percent(k.ytdPct), tone = k.ytdPct),
            Fact("In a year", span ?: "-", from),
            Fact("Dividend yield", plainPct(k.divYield)),
            Fact("Volatility, 30 days", plainPct(k.hv)),
            Fact(volatility, plainPct(k.iv)),
            next?.let { Fact("Next report", longDay(it)) }
        ),
        "Key numbers"
    )
}

@Composable
private fun Trades(s: StockOf, look: StockLook) {
    val trades = look.data.txns.filter { it.symbol == s.symbol && (it.type == "buy" || it.type == "sell") }
        .sortedByDescending { it.date }
    if (trades.isNotEmpty()) {
        Facts(
            trades.take(TRADES).map { t ->
                val did = if (t.type == "buy") "Bought" else "Sold"
                Fact(
                    "$did ${qty(Math.abs(t.quantity))}",
                    txnAmount(t),
                    "${dayText(t.date, look.today)} at ${num(t.price)}"
                )
            },
            "Buys and sells"
        )
    }
    tradeGap(look.data, s.symbol)?.let { HintLine(tradeGapNote(it)) }
}

@Composable
private fun EarningsText(e: Earnings?) {
    if (e == null || e.summary.isEmpty()) return
    val kind = when (e.kind) {
        "recap" -> "Recap"
        "preview" -> "Preview"
        else -> "Insight"
    }
    val head = listOfNotNull(kind, e.at?.takeIf { it.isNotEmpty() }?.let(::longDay)).joinToString(" · ")
    Panel(Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp4)) {
        Text("Earnings", style = Type.headline, color = palette.fg)
        Text(head, style = Type.subheadline, color = palette.fgMuted)
        Text(e.summary, style = Type.body, color = palette.fg)
    }
}

private val OPTION_ROWS: List<Pair<String, (OptionSide) -> String>> = listOf(
    "Bid" to { s -> s.bid?.let(::num) ?: "-" },
    "Ask" to { s -> s.ask?.let(::num) ?: "-" },
    "Implied volatility" to { s -> plainPct(s.iv) },
    "Delta" to { s -> s.delta?.let(::num) ?: "-" },
    "Theta" to { s -> s.theta?.let(::num) ?: "-" },
    "Break-even" to { s -> s.breakEven?.let(::num) ?: "-" },
)

@Composable
private fun OptionsBlock(hub: Hub, symbol: String, cached: OptionSnap?, market: String) {
    var snap by remember { mutableStateOf(cached) }
    var busy by remember { mutableStateOf(false) }
    var done by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf("") }
    val scope = rememberCoroutineScope()
    val refresh = {
        if (hub.readOnly) {
            hub.notify(READ_ONLY_SENT)
        } else if (!busy) {
            busy = true
            done = false
            error = ""
            scope.launch {
                hub.finance.options(symbol)
                    .fold({
                        snap = it
                        done = true
                    }, { error = it.message ?: "Options failed" })
                busy = false
            }
        }
    }
    Column {
        if (error.isNotEmpty()) HintLine(error, error = true)
        val s = snap
        if (s == null) {
            HintLine(
                when {
                    done -> "No options"
                    busy -> "Reading the options"
                    else -> "No options read yet"
                }
            )
        } else {
            Panel(Modifier.padding(horizontal = Tokens.sp6)) {
                Column(verticalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
                    Text(
                        "Expiry ${longDay(s.expiry)} · strike ${num(s.strike)} · as of ${asOf(s.at)}",
                        style = Type.caption,
                        color = palette.fgMuted
                    )
                    ivNote(s, market)?.let { Text(it, style = Type.caption, color = palette.fgMuted) }
                    OptionLine("", "Call", "Put", palette.fgMuted)
                    OPTION_ROWS.forEach { (label, f) -> OptionLine(label, f(s.call), f(s.put), palette.fg) }
                }
            }
        }
        Row(Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp6)) {
            Button(if (busy) "Reading" else "Refresh, up to 2 minutes", { refresh() }, enabled = !busy)
        }
    }
}

@Composable
private fun OptionLine(label: String, call: String, put: String, color: Color) {
    Row(Modifier.fillMaxWidth()) {
        Text(label, Modifier.weight(LABEL_WEIGHT), style = Type.subheadline, color = palette.fgMuted)
        Text(call, Modifier.weight(1f), style = Type.subheadline.merge(tnum), color = color, textAlign = TextAlign.End)
        Text(put, Modifier.weight(1f), style = Type.subheadline.merge(tnum), color = color, textAlign = TextAlign.End)
    }
}
