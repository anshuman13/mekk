package no.pradhan.agentview.nativeapp.finance.markets

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.viewModelScope
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuLabel
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.finance.FinancePage
import no.pradhan.agentview.nativeapp.finance.NotUpdated
import no.pradhan.agentview.nativeapp.finance.Waiting
import no.pradhan.agentview.nativeapp.finance.finance
import no.pradhan.agentview.nativeapp.net.READ_ONLY_SENT
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.Loaded
import no.pradhan.agentview.nativeapp.ui.RoundMenu
import no.pradhan.agentview.nativeapp.ui.WhereHeader

// The whole watchlist on its own page. The field finds a stock on it while you type, and can look for it on Interactive
// Brokers, which takes up to two minutes. Removing one is in the menu of its row.
private val SORT_LABEL =
    mapOf("symbol" to "Symbol", "price" to "Price", "day" to "Today", "ytd" to "This year", "fromHigh" to "From high")
private const val HELD = "Held"

// What the list shows: its order, the typed words, and what Interactive Brokers has for them.
@Stable
private class WatchFind(private val hub: Hub, sort: MutableState<String>) {
    var sort by sort
    var words by mutableStateOf("")
        private set
    var hits by mutableStateOf<List<SearchHit>?>(null)
        private set
    var error by mutableStateOf("")
        private set
    private var run by mutableStateOf<Job?>(null)
    val looking get() = run?.isActive == true && hits == null && error.isEmpty()

    fun type(text: String) {
        words = text
        forget()
    }

    fun forget() {
        run?.cancel()
        run = null
        hits = null
        error = ""
    }

    fun look() {
        val q = words.trim()
        if (q.isEmpty() || looking) return
        forget()
        run = hub.viewModelScope.launch {
            hub.finance.search(q).fold({ hits = it }, { error = it.message ?: "It does not answer" })
        }
    }

    fun has(r: WatchRow): Boolean {
        val text = "${r.symbol} ${r.name}".lowercase()
        return words.lowercase().split(' ').all { it in text }
    }
}

@Composable
internal fun WatchlistPage(
    hub: Hub,
    load: Loaded<MarketData>,
    mine: Boolean,
    acts: MarketActs,
    onBack: () -> Unit
) {
    val sort = rememberSaveable { mutableStateOf(WATCH_SORTS[0]) }
    val find = remember { WatchFind(hub, sort) }
    val remove = rememberRemove(hub, acts.onRetry)
    val market = load.data
    Column(Modifier.fillMaxSize()) {
        WhereHeader(null, FinancePage.Watchlist.under, onBack) {
            RoundMenu("order", "Sort") { close ->
                WATCH_SORTS.forEach { s ->
                    MenuItem(SORT_LABEL[s] ?: s, "", {
                        close()
                        find.sort = s
                    }, checked = s == find.sort)
                }
            }
        }
        LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
            item(key = "title") { LargeTitle(FinancePage.Watchlist.title) }
            if (market == null) {
                item(key = "wait") { Waiting("your watchlist", load.error, acts.onRetry) }
                return@LazyColumn
            }
            if (load.error.isNotEmpty()) item(key = "old") { NotUpdated(acts.onRetry) }
            item(key = "find") { SearchField(find.words, find::type, "Find or add a stock", raised = true) }
            val rows = watchRows(market, find.sort).filter(find::has)
            items(rows, key = { "watch:${it.symbol}" }) { r ->
                val line = listOfNotNull(
                    r.symbol.takeIf { r.name.isNotEmpty() },
                    HELD.takeIf { mine && r.source == "holding" }
                ).joinToString(" · ")
                WatchLine(r, market, acts.onOpen, line, watchMenu(r, mine, remove))
            }
            if (find.words.isNotBlank()) {
                item(key = "ib") { OnBrokers(hub, find, market, rows.isEmpty(), acts) }
            } else {
                item(key = "as-of") { Quoted(market) }
            }
        }
    }
}

@Composable
private fun Quoted(market: MarketData) {
    if (market.watchlist.isEmpty()) {
        return EmptyState("Nothing to watch yet", hint = "Everything you own stands here by itself.", small = false)
    }
    quotesAsOf(market)?.let { HintLine("Prices from ${marketsTime(it.at)}, ${it.session}") }
}

// The way to Interactive Brokers under what the list has, and what it found.
@Composable
private fun OnBrokers(hub: Hub, find: WatchFind, market: MarketData, none: Boolean, acts: MarketActs) = Column {
    val hits = find.hits
    GroupName(if (none) "Not on your watchlist" else "Interactive Brokers", !none, Tokens.listPad)
    when {
        find.looking -> ListRow("Looking on Interactive Brokers", "Up to 2 minutes, and you can leave", dense = true)
        find.error.isNotEmpty() -> ListRow("Could not look", find.error, dense = true, onClick = find::look)
        hits == null -> ListRow(
            "Look on Interactive Brokers",
            "Up to 2 minutes",
            leading = { TileworkIcon("search", null, Tokens.icon, tint = palette.fgMuted) },
            dense = true,
            onClick = find::look
        )
        hits.isEmpty() -> HintLine("It has nothing for “${find.words.trim()}”")
        else -> hits.forEach { h ->
            HitRow(hub, h, market.watchlist.any { it.symbol == h.symbol }) {
                find.type("")
                acts.onRetry()
            }
        }
    }
}

// A holding is always on the list, and the menu only says so while your portfolio may be seen.
private fun watchMenu(
    r: WatchRow,
    mine: Boolean,
    onRemove: (WatchRow) -> Unit
): @Composable ColumnScope.(dismiss: () -> Unit) -> Unit = { close ->
    val held = r.source == "holding"
    if (r.ytdPct != null) MenuLabel("This year ${percent(r.ytdPct)}")
    if (r.fromHighPct != null) MenuLabel("${percent(r.fromHighPct)} from the high")
    if (held && mine) MenuLabel("You own it, so it stays on the list")
    MenuItem("Remove from the watchlist", "trash", {
        close()
        onRemove(r)
    }, danger = true, enabled = !held)
}

@Composable
private fun rememberRemove(hub: Hub, onChange: () -> Unit): (WatchRow) -> Unit {
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    return { r ->
        if (hub.readOnly) {
            hub.notify(READ_ONLY_SENT)
        } else if (!busy) {
            busy = true
            scope.launch {
                hub.notify(
                    hub.finance.unwatch(r.symbol)
                        .fold({ "Removed ${r.symbol}" }, { "Could not remove ${r.symbol}: ${it.message}" })
                )
                busy = false
                onChange()
            }
        }
    }
}
