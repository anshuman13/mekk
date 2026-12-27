package no.pradhan.agentview.nativeapp.finance.markets

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.finance.finance
import no.pradhan.agentview.nativeapp.net.READ_ONLY_SENT
import no.pradhan.agentview.nativeapp.net.protocolJson

// GET /api/finance/search?q=: IB contracts on the mini; POST /api/finance/watchlist or /api/finance/open takes one
// back.
@Serializable
data class SearchHit(
    val symbol: String,
    val conid: Long,
    val exchange: String = "",
    val secType: String = "",
    val name: String = "",
    val currency: String = ""
)

// GET /api/finance/opened: the last instruments opened from search, newest first.
@Serializable
data class Opened(
    val key: String,
    val conid: Long = 0,
    val secType: String = "",
    val name: String? = null,
    val exchange: String? = null
)

fun parseOpened(body: String): List<Opened> = protocolJson.decodeFromString(ListSerializer(Opened.serializer()), body)

private fun hitMeta(vararg parts: String?) = parts.filter { !it.isNullOrEmpty() }.joinToString(" · ")

@Composable
private fun busy(text: String): @Composable RowScope.() -> Unit = {
    Text(text, style = Type.caption, color = palette.fgMuted)
}

@Composable
private fun HitSearch(
    hub: Hub,
    title: String,
    label: String,
    onClose: () -> Unit,
    hit: @Composable (SearchHit) -> Unit,
    idle: @Composable () -> Unit = {
    }
) {
    var text by remember { mutableStateOf("") }
    var hits by remember { mutableStateOf<List<SearchHit>?>(null) }
    var searching by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf("") }
    val scope = rememberCoroutineScope()
    val search = {
        val q = text.trim()
        if (q.isNotEmpty() && !searching) {
            searching = true
            error = ""
            scope.launch {
                hub.finance.search(q)
                    .fold({ hits = it }, {
                        hits = null
                        error = it.message ?: "Search failed"
                    })
                searching = false
            }
        }
    }
    Sheet(onClose, title, padded = false) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            SearchField(text, { text = it }, label, Modifier.weight(1f))
            Button(if (searching) "Searching…" else "Search", {
                search()
            }, Modifier.padding(end = Tokens.listPad), size = ButtonSize.Sm, enabled = text.isNotBlank() && !searching)
        }
        when {
            searching -> HintLine("Searching IB, this can take a minute")
            error.isNotEmpty() -> HintLine(error, error = true)
            hits?.isEmpty() == true -> HintLine("No matches")
            hits != null -> hits?.forEach { hit(it) }
            else -> idle()
        }
    }
}

// Finance header search: a tapped match opens its detail page while the server backfills it; the last 10 opened sit
// under the box.
@Composable
fun SearchSheet(hub: Hub, onClose: () -> Unit, onOpen: (String) -> Unit) {
    var opened by remember { mutableStateOf<List<Opened>>(emptyList()) }
    var opening by remember { mutableStateOf<Long?>(null) }
    val scope = rememberCoroutineScope()
    LaunchedEffect(Unit) {
        opened = hub.finance.opened()
    }
    val go = { key: String ->
        onClose()
        onOpen(key)
    }
    val open = { h: SearchHit ->
        if (hub.readOnly) {
            hub.notify(READ_ONLY_SENT)
        } else if (opening == null) {
            opening = h.conid
            scope.launch {
                hub.finance.open(h)
                    .fold({ go(it) }, { hub.notify("Could not open ${h.symbol}: ${it.message}") })
                opening = null
            }
        }
    }
    HitSearch(
        hub,
        "Search",
        "Stock, ETF or index",
        onClose,
        hit = { h ->
            ListRow(
                "${h.symbol} ${h.name}".trim(),
                hitMeta(h.exchange, h.secType),
                state = if (opening == h.conid) busy("Opening…") else null,
                onClick = if (opening != null) null else { { open(h) } },
            )
        },
    ) {
        if (opened.isNotEmpty()) {
            SectionHeader("Opened")
            opened.forEach { o ->
                ListRow(
                    "${o.key} ${o.name ?: ""}".trim(),
                    hitMeta(
                        o.exchange,
                        o.secType
                    ),
                    onClick = {
                        go(o.key)
                    }
                )
            }
        }
    }
}

// What Interactive Brokers found for the watchlist: a tap adds it, which starts to load its prices.
@Composable
internal fun HitRow(hub: Hub, h: SearchHit, listed: Boolean, onAdded: () -> Unit) {
    var adding by remember(h) { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val add = {
        if (hub.readOnly) {
            hub.notify(READ_ONLY_SENT)
        } else {
            adding = true
            scope.launch {
                hub.finance.watch(h).fold({ added ->
                    val name = h.name.ifEmpty { h.symbol }
                    hub.notify("$name is ${if (added) "" else "already "}on your watchlist")
                    onAdded()
                }, { hub.notify("Could not add ${h.symbol}: ${it.message}") })
                adding = false
            }
        }
        Unit
    }
    val end = when {
        listed -> "On the watchlist"
        adding -> "Adding"
        else -> "Add"
    }
    ListRow(
        h.name.ifEmpty { h.symbol },
        hitMeta(h.symbol, h.exchange, h.currency),
        dense = true,
        muted = listed,
        state = busy(end),
        onClick = add.takeUnless { listed || adding }
    )
}

suspend fun addToWatchlist(hub: Hub, e: WatchEntry): String {
    val conid = e.conid ?: return "Could not add ${e.symbol}: no IB contract"
    val hit = SearchHit(e.symbol, conid, e.exchange, e.secType, e.name, e.currency)
    return hub.finance.watch(hit)
        .fold({ "Added ${e.symbol} to the watchlist" }, { "Could not add ${e.symbol}: ${it.message}" })
}
