package no.pradhan.agentview.nativeapp.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.MacButton
import no.pradhan.agentview.nativeapp.app.MacOption
import no.pradhan.agentview.nativeapp.app.MacRow
import no.pradhan.agentview.nativeapp.app.away.useMac
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.forgetMac
import no.pradhan.agentview.nativeapp.app.hub.knownMacs
import no.pradhan.agentview.nativeapp.app.hub.lookAgain
import no.pradhan.agentview.nativeapp.app.hub.macAnswers
import no.pradhan.agentview.nativeapp.app.hub.macs
import no.pradhan.agentview.nativeapp.app.macName
import no.pradhan.agentview.nativeapp.app.macRows
import no.pradhan.agentview.nativeapp.app.removeAsks
import no.pradhan.agentview.nativeapp.net.Away
import no.pradhan.agentview.nativeapp.net.attempt

// Settings, Macs: the Macs that run Mekk, an address typed by hand behind "Other address", what runs on the one in use
// and the update of this app.
@Composable
internal fun OriginScreen(hub: Hub, onDone: () -> Unit) {
    val origin by hub.origin.collectAsStateWithLifecycle()
    val away by hub.shell.away.collectAsStateWithLifecycle()
    var other by remember { mutableStateOf(false) }
    val mac = usedMac(hub)
    val go = { url: String ->
        hub.useMac(url)
        onDone()
    }
    SettingsPage("Macs", onDone) {
        MacList(hub, go, removes = true)
        if (away == Away.Mac) {
            RowGroup(
                null,
                { ListRow("What to check", "$mac is awake, and this phone is on NetBird") },
                { SettingsRow("Address", value = origin.substringAfter("://")) }
            )
        }
        if (other) {
            OtherAddress(origin, go)
        } else {
            RowGroup(null, { SettingsRow("Other address", value = "", onClick = { other = true }) })
        }
        if (away != Away.Mac) MacRuns(hub, mac)
        UpdateRows(hub)
    }
}

// Opened from the top of the menu. A Mac picked here shows its sessions.
@Composable
fun MacSheet(hub: Hub, onDismiss: () -> Unit) {
    Sheet(onDismiss, "Use Mekk on", padded = false) {
        MacList(hub, { url ->
            onDismiss()
            hub.useMac(url, sessions = true)
        }, removes = false)
    }
}

@Composable
private fun MacList(hub: Hub, onPick: (String) -> Unit, removes: Boolean) {
    val origin by hub.origin.collectAsStateWithLifecycle()
    val network by hub.network.collectAsStateWithLifecycle()
    val away by hub.shell.away.collectAsStateWithLifecycle()
    var known by remember(origin) { mutableStateOf(hub.knownMacs()) }
    val answers = remember(origin) { mutableStateMapOf<String, Boolean>() }
    val scope = rememberCoroutineScope()
    val ask: suspend (String) -> Unit = { url ->
        answers[url] = hub.macAnswers(url)
        known = hub.knownMacs()
    }
    // Without a network none of them can be asked.
    LaunchedEffect(origin, network, away == Away.Mac) {
        answers.clear()
        if (!network) return@LaunchedEffect
        val first = known.map { it.url }.filter { it != origin }
        first.forEach { launch { ask(it) } }
        attempt { hub.macs(origin) }
        known = hub.knownMacs()
        known.map { it.url }.filter { it != origin && it !in first }.forEach { launch { ask(it) } }
    }
    var asks by remember { mutableStateOf<MacRow?>(null) }
    val remove = { m: MacRow ->
        hub.forgetMac(m.url)
        known = hub.knownMacs()
    }
    val used = MacOption(macName(known, origin), origin)
    val shown = macRows(known, used, away == Away.Mac, answers, System.currentTimeMillis())
    val lines = shown.map { m ->
        val press: () -> Unit = {
            when {
                m.button == MacButton.Use -> onPick(m.url)
                m.on -> hub.lookAgain()
                else -> {
                    answers.remove(m.url)
                    scope.launch { ask(m.url) }
                }
            }
        }
        val waits = { hub.outbox.items.value.count { it.mac == m.url } }
        val gone: () -> Unit = { if (removeAsks(waits()) == null) remove(m) else asks = m }
        @Composable { MacLine(m, press, gone.takeIf { removes && !m.on }) }
    }
    RowGroup(null, lines)
    asks?.let { m ->
        val waiting = hub.outbox.items.value.count { it.mac == m.url }
        ConfirmDialog(
            "Remove ${m.name}?",
            removeAsks(waiting).orEmpty(),
            "Remove",
            { remove(m) },
            onDismiss = { asks = null }
        )
    }
}

@Composable
private fun MacLine(mac: MacRow, onPress: () -> Unit, onRemove: (() -> Unit)?) {
    val button: @Composable RowScope.() -> Unit = { Button(mac.button?.name.orEmpty(), onPress) }
    val menu: @Composable ColumnScope.(() -> Unit) -> Unit = { close ->
        MenuItem("Remove from the list", "trash", {
            close()
            onRemove?.invoke()
        })
    }
    ListRow(
        mac.name,
        if (mac.on && mac.button != null) AnnotatedString(mac.under, SpanStyle(color = palette.err)) else mac.under,
        trailing = button.takeIf { mac.button != null },
        menu = menu.takeIf { onRemove != null }
    )
}

@Composable
private fun OtherAddress(origin: String, onGo: (String) -> Unit) {
    var text by remember { mutableStateOf(origin) }
    Column(Modifier.padding(Tokens.listPad), verticalArrangement = Arrangement.spacedBy(Tokens.sp6)) {
        TextField(text, { text = it }, label = "Address", singleLine = true)
        Button("Connect", { onGo(text) }, variant = ButtonVariant.Filled, fill = true)
    }
}
