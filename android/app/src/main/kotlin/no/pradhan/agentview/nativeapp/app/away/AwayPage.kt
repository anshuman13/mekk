package no.pradhan.agentview.nativeapp.app.away

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.Group
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import no.pradhan.agentview.nativeapp.app.AWAY_ROUTE
import no.pradhan.agentview.nativeapp.app.KnownMac
import no.pradhan.agentview.nativeapp.app.MORDINS
import no.pradhan.agentview.nativeapp.app.NoticeOp
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.knownMacs
import no.pradhan.agentview.nativeapp.app.hub.lookAgain
import no.pradhan.agentview.nativeapp.app.hub.macAnswers
import no.pradhan.agentview.nativeapp.app.hub.mordinMac
import no.pradhan.agentview.nativeapp.app.hub.seenAt
import no.pradhan.agentview.nativeapp.app.keptOf
import no.pradhan.agentview.nativeapp.app.push.sameAddress
import no.pradhan.agentview.nativeapp.app.waiting.chatName
import no.pradhan.agentview.nativeapp.chat.waiting.shown
import no.pradhan.agentview.nativeapp.net.Away
import no.pradhan.agentview.nativeapp.settings.usedMac
import no.pradhan.agentview.nativeapp.ui.LocalAway

// The known Macs that answer, the one used last first.
internal suspend fun Hub.macsThatAnswer(): List<KnownMac> = coroutineScope {
    knownMacs().filterNot { sameAddress(it.url, origin.value) }.map { m ->
        async { m.takeIf { macAnswers(m.url) } }
    }.awaitAll().filterNotNull().sortedByDescending { it.used }
}

// Since when the Mac is away, the way on, what waits for it and what to check. Every Mac reaches the same Mordin, so
// for his there is no other to use. It closes when the Mac is back.
@Composable
internal fun AwayPage(hub: Hub, at: Place, onBack: () -> Unit) {
    val mordins = at.id == MORDINS
    val used = usedMac(hub)
    val name = if (mordins) hub.mordinMac() else used
    val origin by hub.origin.collectAsStateWithLifecycle()
    val url = if (mordins) hub.knownMacs().firstOrNull { it.name == name }?.url else origin
    CloseOnceOver(hub)
    Column(Modifier.fillMaxSize()) {
        PageHeader("$name does not answer", onBack = onBack)
        Column(Modifier.verticalScroll(rememberScrollState())) {
            Since(if (mordins) hub.codex.state.value.lastSync else hub.seenAt())
            WaysOn(hub, others = !mordins)
            if (!mordins) WaitsFor(hub, name, origin)
            Checks(name, url)
        }
    }
}

// Also when the phone's own network is what is gone.
@Composable
private fun CloseOnceOver(hub: Hub) {
    val what by hub.shell.away.collectAsStateWithLifecycle()
    val over = !LocalAway.current || what == Away.Network
    LaunchedEffect(over) { if (over) hub.move { it.without(AWAY_ROUTE) } }
}

@Composable
private fun Since(seen: Long) {
    val since = sinceLine(seen, System.currentTimeMillis())
    if (since.isEmpty()) return
    Text(since, Modifier.padding(horizontal = Tokens.listPad), style = Type.body, color = palette.fgMuted)
}

@Composable
private fun WaysOn(hub: Hub, others: Boolean) {
    var tries by remember { mutableIntStateOf(0) }
    // Null while it looks for the first time.
    val found by produceState(if (others) null else emptyList<KnownMac>(), tries) {
        if (others) value = hub.macsThatAnswer()
    }
    val other = found?.firstOrNull()
    Row(Modifier.padding(Tokens.listPad), horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
        if (other != null) Button("Use ${other.name}", { hub.useMac(other.url) }, variant = ButtonVariant.Filled)
        val alone = found?.isEmpty() == true
        val retry = {
            hub.lookAgain()
            tries++
        }
        Button("Retry", { retry() }, variant = if (alone) ButtonVariant.Filled else ButtonVariant.Outlined)
    }
}

@Composable
private fun WaitsFor(hub: Hub, name: String, mac: String) {
    val outbox by hub.outbox.items.collectAsStateWithLifecycle()
    val waiting = outbox.filter { it.mac == mac }
    val kept = remember { keptOf(hub.app) }
    val given by kept.now.collectAsStateWithLifecycle()
    // A stop of Mordin's replies has its own page.
    val answers = given.filter { sameAddress(it.notice.origin, mac) && it.op != NoticeOp.STOP_REPLIES }
    if (waiting.isEmpty() && answers.isEmpty()) return
    SectionHeader("Waits for $name")
    Group {
        answers.forEach { a ->
            ListRow(
                a.said,
                a.notice.chatName().ifEmpty { null },
                clamp = 2,
                trailing = { Button("Undo", { kept.takeBack(a.key) }, variant = ButtonVariant.Plain) }
            )
        }
        waiting.forEach { q ->
            val chat = hub.store.state.value.live.firstOrNull { it.id == q.chat }?.title.orEmpty()
            ListRow(
                q.shown,
                chat.ifEmpty { hub.savedTitle(q.chat) }.ifEmpty { null },
                clamp = 2,
                trailing = { Button("Undo", { hub.takeBack(q) }, variant = ButtonVariant.Plain) }
            )
        }
    }
}

@Composable
private fun Checks(name: String, url: String?) {
    val copy = rememberCopyText()
    SectionHeader("If it stays like this")
    Group {
        ListRow("Check that $name is awake")
        ListRow("Check that both are in NetBird")
        url?.substringAfter("://")?.let { address ->
            ListRow(
                "Address",
                trailing = { Text(address, style = Type.body, color = palette.fgMuted) },
                onClick = { copy(address, "Address") }
            )
        }
    }
}
