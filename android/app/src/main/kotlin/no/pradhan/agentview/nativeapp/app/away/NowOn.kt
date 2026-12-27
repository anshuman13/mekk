package no.pradhan.agentview.nativeapp.app.away

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.Tokens
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.app.AWAY_ROUTE
import no.pradhan.agentview.nativeapp.app.CHAT_ROUTE
import no.pradhan.agentview.nativeapp.app.History
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.Tab
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.knownMacs
import no.pradhan.agentview.nativeapp.app.hub.saveOrigin
import no.pradhan.agentview.nativeapp.app.macName
import no.pradhan.agentview.nativeapp.app.macUrl
import no.pradhan.agentview.nativeapp.app.overChat
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.settings.usedMac

private const val KEY = "nowOn"

// The Mac you were on before a switch, with where you were on it. at: the page the switch led to, null until it shows.
@Serializable
data class NowOn(val first: String, val history: History, val chat: String, val at: Place? = null) {
    // The line stays while messages wait for the first Mac, and goes when you open another page. Null when it goes.
    fun on(top: Place, following: Boolean, waits: Boolean): NowOn? = when {
        following -> copy(at = null)
        waits || at == null -> copy(at = top)
        top.same(at) -> this
        // A wide window opens the chat beside Sessions by itself.
        at.tab == Tab.Sessions && top.route == CHAT_ROUTE -> copy(at = top)
        else -> null
    }
}

// Kept when Android stops the app.
class NowOnKept(private val saved: SavedStateHandle) {
    private val flow = MutableStateFlow(
        saved.get<String>(KEY)?.let { runCatching { protocolJson.decodeFromString<NowOn>(it) }.getOrNull() }
    )
    val now: StateFlow<NowOn?> = flow

    fun set(to: NowOn?) {
        flow.value = to
        saved[KEY] = to?.let { protocolJson.encodeToString(it) }
    }
}

// An open chat is on the Mac you leave, so its list shows instead. sessions: also from any other page.
fun Hub.useMac(address: String, sessions: Boolean = false) {
    val url = macUrl(address)
    if (url.isEmpty() || url == origin.value) return
    val from = history.value.without(AWAY_ROUTE)
    nowOn.set(NowOn(origin.value, from, store.wanted))
    saveOrigin(url)
    move { if (sessions || overChat(from.top.route)) from.tap(Tab.Sessions) else from }
}

// Also while the first Mac is away: you are then on the page you came from, with the line.
fun Hub.backToFirst() {
    val to = nowOn.now.value ?: return
    nowOn.set(null)
    saveOrigin(to.first)
    move { to.history }
    if (to.chat.isNotEmpty()) open(to.chat)
}

// shown: false while the line about a Mac that is away has its place.
@Composable
internal fun NowOnLine(hub: Hub, top: Place, shown: Boolean) {
    val now by hub.nowOn.now.collectAsStateWithLifecycle()
    val link by hub.link.collectAsStateWithLifecycle()
    val outbox by hub.outbox.items.collectAsStateWithLifecycle()
    val to = now ?: return
    val waiting = outbox.count { it.mac == to.first }
    LaunchedEffect(top, link != null, waiting > 0) {
        hub.nowOn.now.value?.let { n ->
            val next = n.on(top, link != null, waiting > 0)
            if (next != n) hub.nowOn.set(next)
        }
    }
    if (!shown) return
    val first = remember(to.first) { macName(hub.knownMacs(), to.first) }
    Banner(
        nowOnLine(usedMac(hub), first, waiting),
        Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
        status = Status.Neutral,
        action = "Back to $first",
        onAction = hub::backToFirst,
        onDismiss = { hub.nowOn.set(null) }
    )
}
