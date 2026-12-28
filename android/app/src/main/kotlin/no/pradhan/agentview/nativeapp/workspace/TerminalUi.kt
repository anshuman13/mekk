package no.pradhan.agentview.nativeapp.workspace

import android.os.Handler
import android.os.Looper
import android.view.Choreographer
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.input.ImeAction
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Chip
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.Mono
import io.github.anshuman13.tilework.TabItem
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.colors.TileworkColors
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.closeTerminal
import no.pradhan.agentview.nativeapp.app.hub.newTerminal
import no.pradhan.agentview.nativeapp.app.hub.terminals
import no.pradhan.agentview.nativeapp.app.hub.write
import no.pradhan.agentview.nativeapp.folders.rememberFolder
import no.pradhan.agentview.nativeapp.net.LiveSocket
import no.pradhan.agentview.nativeapp.net.enc
import no.pradhan.agentview.nativeapp.ui.FolderHeader
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.PageTabs
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.select

// Terminal: the chat's shells as a read view of their output, with a line
// input and the phone keys.
@Composable
fun TerminalScreen(hub: Hub, onBack: () -> Unit) {
    val shownId by hub.store.state.select { it.shownId }
    val chat = shownId
    val (load, reload) = rememberLoad(chat) { hub.terminals() }
    val tabs = load.data ?: emptyList()
    var active by rememberSaveable(chat) { mutableStateOf("") }
    val want by hub.termId.collectAsStateWithLifecycle()
    LaunchedEffect(want) {
        want?.let { w ->
            active = w
            hub.termId.value = null
            if (tabs.none { it.id == w }) reload()
        }
    }
    val id = tabs.firstOrNull { it.id == active }?.id ?: tabs.lastOrNull()?.id
    var failed by remember(chat) { mutableStateOf(false) }
    val screen = remember(id) { TermScreen() }
    val copyText = rememberCopyText()
    val open = {
        hub.newTerminal("The terminal did not open") { ok ->
            failed = !ok
            active = ""
            if (ok) reload()
        }
    }

    Column(Modifier.fillMaxSize()) {
        FolderHeader(rememberFolder(hub), onBack) {
            RoundMore { close ->
                MenuItem("New terminal", "add", {
                    close()
                    open()
                }, enabled = !hub.readOnly)
                MenuItem("Copy all", "copy", {
                    close()
                    copyText(screen.lines().joinToString("\n") { it.text }.trimEnd(), "Output")
                }, enabled = id != null)
                MenuItem("Refresh", "refresh", {
                    close()
                    reload()
                })
                MenuSeparator()
                MenuItem("Close this terminal", "close", {
                    close()
                    if (id != null) hub.closeTerminal(id) { if (it) reload() }
                }, enabled = id != null && !hub.readOnly)
            }
        }
        LargeTitle("Terminal")
        if (tabs.size > 1) {
            PageTabs(tabs.map { TabItem(it.id, it.name.ifEmpty { "Terminal" }) }, id.orEmpty()) { active = it }
        }
        when {
            load.data == null -> LoadState("the terminals", load, reload)
            id == null -> NoTerminal(hub, failed, open)
            else -> TermView(hub, id, screen, onGone = reload)
        }
    }
}

@Composable
private fun ColumnScope.NoTerminal(hub: Hub, failed: Boolean, onOpen: () -> Unit) {
    val title = if (failed) "The terminal did not open" else "No terminal is open"
    Box(Modifier.weight(1f)) { EmptyState(title, icon = "terminal", small = false) }
    if (hub.readOnly) return
    FootButtons(hub.shell.snackFloor) {
        FootButton(if (failed) "Retry" else "New terminal", onOpen, filled = true)
    }
}

@Composable
private fun TermView(hub: Hub, id: String, screen: TermScreen, onGone: () -> Unit) {
    var version by remember(id) { mutableIntStateOf(0) }
    val origin by hub.origin.collectAsStateWithLifecycle()
    val list = rememberLazyListState()
    val follow = remember(id) { booleanArrayOf(true) }
    val socket = remember(id, origin) {
        val main = Handler(Looper.getMainLooper())
        // Output batches are written as they come, and the lines are rebuilt at most once a frame.
        var queued = false
        val redraw = Choreographer.FrameCallback {
            queued = false
            version++
        }
        LiveSocket(
            hub.client,
            "${wsOrigin(origin)}/ws?term=${enc(id)}",
            onText = { t ->
                main.post {
                    follow[0] = !list.canScrollForward
                    screen.write(t)
                    if (!queued) {
                        queued = true
                        Choreographer.getInstance().postFrameCallback(redraw)
                    }
                }
            },
            onOpen = {
                screen.reset()
                version++
            },
            onGone = onGone,
        )
    }
    DisposableEffect(socket) {
        socket.open()
        onDispose { socket.close() }
    }
    val lines = remember(version) { screen.lines() }
    LaunchedEffect(lines.size, version) { if (follow[0] && lines.isNotEmpty()) list.scrollToItem(lines.lastIndex) }
    val scroll = rememberScrollState()
    fun send(data: String) { if (hub.writes.allowed()) socket.send(termInput(data)) }

    Column(Modifier.fillMaxSize()) {
        val card = Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4)
            .clip(RoundedCornerShape(Tokens.radiusSheet)).background(palette.containerLow)
        Box(Modifier.weight(1f).fillMaxWidth().then(card)) {
            LazyColumn(Modifier.fillMaxSize().padding(horizontal = Tokens.sp6, vertical = Tokens.sp4), state = list) {
                itemsIndexed(
                    lines,
                    key = { i, _ -> i },
                    contentType = { _, _ -> "line" }
                ) { _, l ->
                    Text(
                        termText(l),
                        Modifier.horizontalScroll(scroll),
                        style = TermMono,
                        color = palette.fg,
                        softWrap = false
                    )
                }
            }
        }
        TermInput(id, ::send)
    }
}

// The keys a phone does not have, and the field for a command.
@Composable
private fun TermInput(id: String, send: (String) -> Unit) = Column {
    var input by rememberSaveable(id) { mutableStateOf("") }
    Row(
        Modifier.fillMaxWidth().horizontalScroll(
            rememberScrollState()
        ).padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
        horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)
    ) {
        TERM_KEYS.forEach { (label, seq) -> Chip(label, { send(seq) }) }
    }
    Row(Modifier.fillMaxWidth().padding(start = Tokens.listPad, end = Tokens.sp2, bottom = Tokens.sp4)) {
        TextField(
            input,
            { input = it },
            Modifier.weight(1f),
            placeholder = "Type a command",
            singleLine = true,
            pill = true,
            style = TermMono,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send, autoCorrectEnabled = false),
            keyboardActions = KeyboardActions(onSend = {
                send(input + "\r")
                input = ""
            }),
        )
        IconBtn("send", "Send", {
            send(input + "\r")
            input = ""
        })
    }
}

internal fun termColors(c: TileworkColors): List<Color> = listOf(
    c.ansi0, c.ansi1, c.ansi2, c.ansi3, c.ansi4, c.ansi5, c.ansi6, c.ansi7,
    c.ansi8, c.ansi9, c.ansi10, c.ansi11, c.ansi12, c.ansi13, c.ansi14, c.ansi15,
)

@Composable
private fun termText(l: TermLine): AnnotatedString {
    if (l.runs.isEmpty()) return AnnotatedString(l.text)
    val colors = termColors(palette)
    return buildAnnotatedString {
        append(l.text)
        for (r in l.runs) if (r.end <= l.text.length) addStyle(SpanStyle(color = colors[r.color]), r.start, r.end)
    }
}

private val TermMono: TextStyle
    @Composable get() = Mono.copy(fontSize = Tokens.fsSm, lineHeight = Tokens.lineSm)
