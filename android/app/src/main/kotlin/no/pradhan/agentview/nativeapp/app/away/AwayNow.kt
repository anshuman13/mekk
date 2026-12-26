package no.pradhan.agentview.nativeapp.app.away

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.CANT_REACH
import no.pradhan.agentview.nativeapp.net.Away
import no.pradhan.agentview.nativeapp.net.OFFLINE_DELAY_MS
import no.pradhan.agentview.nativeapp.net.awayNow
import no.pradhan.agentview.nativeapp.ui.select

// What does not answer now. mordins: the page shows Mordin's rows, so his Mac counts too.
internal data class AwayNow(val what: Away, val down: Boolean)

@Composable
internal fun rememberAway(hub: Hub, mordins: Boolean): AwayNow {
    val connected by hub.connected.collectAsStateWithLifecycle()
    val network by hub.network.collectAsStateWithLifecycle()
    val reached by hub.codex.state.select { !it.reconnecting && it.error != CANT_REACH }
    val mordin = reached || !mordins
    // A drop of the Mac and one of Mordin's Mac each get their own seconds.
    var over by remember(connected, connected && mordin) { mutableStateOf(false) }
    LaunchedEffect(connected, connected && mordin) {
        delay(OFFLINE_DELAY_MS)
        over = true
    }
    val what = awayNow(connected, network, mordin, over)
    LaunchedEffect(what) { hub.shell.away.value = what }
    return AwayNow(what, !connected || !mordin)
}

// The Mac in use is away, with or without a network. Mordin's alone does not count.
@Composable
internal fun rememberMacAway(hub: Hub): Boolean {
    val away by hub.shell.away.collectAsStateWithLifecycle()
    return away == Away.Mac || away == Away.Network
}
