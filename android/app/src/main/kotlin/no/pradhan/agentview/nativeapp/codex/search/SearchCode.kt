package no.pradhan.agentview.nativeapp.codex.search

import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.chatPlace
import no.pradhan.agentview.nativeapp.app.hub.filesNamed
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.loadBin
import no.pradhan.agentview.nativeapp.app.hub.refreshWorkspace
import no.pradhan.agentview.nativeapp.sessions.SessionDialogs
import no.pradhan.agentview.nativeapp.sessions.SessionRows
import no.pradhan.agentview.nativeapp.sessions.all.AnyChat
import no.pradhan.agentview.nativeapp.sessions.all.ChatRow
import no.pradhan.agentview.nativeapp.sessions.all.Filter
import no.pradhan.agentview.nativeapp.sessions.all.Said
import no.pradhan.agentview.nativeapp.sessions.all.everyChat
import no.pradhan.agentview.nativeapp.sessions.all.found
import no.pradhan.agentview.nativeapp.sessions.all.rememberLook
import no.pradhan.agentview.nativeapp.sessions.rememberSessionRows
import no.pradhan.agentview.nativeapp.sessions.sessionGroups
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.workspace.FileHit
import no.pradhan.agentview.nativeapp.workspace.parentOf

// What the search finds beside Mordin's: the sessions by their name and by what was said in them, and files by name.

private const val FEW_SESSIONS = 5
private const val LAST_SESSIONS = 5

// asking: what was said and the files are still searched.
internal class CodeHits(
    val rows: SessionRows,
    val sessions: List<AnyChat>,
    val files: List<FileHit>,
    private val asking: Boolean,
    all: MutableState<Boolean>
) {
    var all by all
    val none get() = sessions.isEmpty() && files.isEmpty() && !asking
}

@Composable
internal fun rememberCodeHits(hub: Hub, query: String, settled: String): CodeHits {
    val dialogs = remember { SessionDialogs() }
    val rows = rememberSessionRows(hub, dialogs) {
        hub.go(hub.chatPlace(hub.store.wanted, transcript = hub.findRequest.value != null))
    }
    val bin by hub.bin.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) {
        hub.refreshWorkspace()
        hub.loadBin()
    }
    val look = rememberLook(rows, query)
    val every = remember(rows.live, rows.ws, bin) {
        everyChat(sessionGroups(rows.live, rows.ws), bin.orEmpty(), rows.ws)
    }
    val shown = remember(every, look, query) { found(every, look.hits, query, Filter.All) }
    val all = remember(settled) { mutableStateOf(false) }
    val named = rememberFiles(hub, settled)
    return CodeHits(rows, shown, named.files, look.said == Said.Asking || named.words != settled, all)
}

// The files found for `words`.
private class NamedFiles(val words: String, val files: List<FileHit>)

// Those of the letters before stay until the new ones are found.
@Composable
private fun rememberFiles(hub: Hub, words: String): NamedFiles {
    val chat by hub.store.state.select { it.shownId }
    val (load, _) = rememberLoad(chat, words) {
        if (words.isBlank()) emptyList() else hub.filesNamed(words, chat)
    }
    var named by remember { mutableStateOf(NamedFiles("", emptyList())) }
    LaunchedEffect(load) { if (!load.busy) named = NamedFiles(words, load.data.orEmpty()) }
    return named
}

// The sessions used last, before anything is typed.
internal fun LazyListScope.lastUsed(code: CodeHits) {
    val last = code.sessions.sortedByDescending { it.at }.take(LAST_SESSIONS)
    items(last, key = { "used-${it.id}" }) { ChatRow(code.rows, it, Filter.All, "", picks = false) }
}

internal fun LazyListScope.foundSessions(code: CodeHits, query: String, scope: String) {
    val alone = scope == SESSIONS
    if (code.sessions.isEmpty() || (!alone && scope != "all")) return
    val shown = if (code.all || alone) code.sessions else code.sessions.take(FEW_SESSIONS)
    if (!alone) item(key = "sessions") { GroupName("Sessions", first = true, inset = Tokens.listPad) }
    items(shown, key = { "session-${it.id}" }) { ChatRow(code.rows, it, Filter.All, query, picks = false) }
    val left = code.sessions.size - shown.size
    if (left > 0) item(key = "sessions-more") { MoreRow("Show $left more", { code.all = true }) }
}

internal fun LazyListScope.foundFiles(files: List<FileHit>, onOpen: (String) -> Unit) {
    if (files.isEmpty()) return
    item(key = "files") { GroupName("Files", first = false, inset = Tokens.listPad) }
    items(files, key = { "file-${it.dir}-${it.path}" }) { f ->
        ItemRow(
            f.path.substringAfterLast('/'),
            { onOpen(f.open) },
            RowLead.Icon("file"),
            line = listOf(f.project, parentOf(f.path)).filter { it.isNotEmpty() }.joinToString(" · ")
        )
    }
}
