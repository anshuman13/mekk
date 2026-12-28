package no.pradhan.agentview.nativeapp.folders

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.plural
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.map
import no.pradhan.agentview.nativeapp.app.FOLDER_ROUTE
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.newChat
import no.pradhan.agentview.nativeapp.app.hub.notify
import no.pradhan.agentview.nativeapp.app.menu.CHANGES_ROUTE
import no.pradhan.agentview.nativeapp.chat.allwork.live
import no.pradhan.agentview.nativeapp.chat.chats.id
import no.pradhan.agentview.nativeapp.chat.running.Running
import no.pradhan.agentview.nativeapp.net.LiveChat
import no.pradhan.agentview.nativeapp.sessions.ChatState
import no.pradhan.agentview.nativeapp.sessions.SessionEntry
import no.pradhan.agentview.nativeapp.sessions.Workspace
import no.pradhan.agentview.nativeapp.sessions.folderKey
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.sessions.mark
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.workspace.shownCwd

fun folderPlace(cwd: String) = Place(FOLDER_ROUTE, cwd)

// "3 changed files", null when nothing is.
fun changedFiles(n: Int) = if (n == 0) null else plural(n, "changed file")

fun Workspace.folderOf(cwd: String) = folderKey(cwd, repos, trees)

// The chat whose folder the pages of files and changes read: one in the folder itself goes before one in a copy of it,
// then the last used.
internal fun liveIn(folder: String, live: List<LiveChat>, ws: Workspace): LiveChat? =
    live.filter { !it.archived && ws.folderOf(it.cwd) == folder }
        .maxWithOrNull(compareBy({ it.cwd == folder }, { it.lastActive }))

internal fun savedIn(folder: String, ws: Workspace): String? =
    ws.saved.filter { ws.folderOf(it.cwd) == folder }
        .maxWithOrNull(compareBy({ it.cwd == folder }, { it.lastModified }))?.sessionId

// Opens the chat of the folder, as its files and changes are read there. False when it has none.
internal suspend fun Hub.openIn(folder: String): Boolean {
    val ws = workspace.value
    liveIn(folder, store.state.value.live, ws)?.let {
        open(it.id)
        return true
    }
    return savedIn(folder, ws)?.let { openSaved(it) } == true
}

// Every chat of the folder, by what it does.
internal fun folderList(chats: List<SessionEntry>): List<Pair<String, List<SessionEntry>>> {
    val by = chats.groupBy { e ->
        val mark = e.mark()
        when {
            mark == ChatState.Needs -> "Needs you"
            e.pinned -> "Pinned"
            mark == ChatState.Running -> "Working"
            else -> "Earlier"
        }
    }
    return listOf("Needs you", "Pinned", "Working", "Earlier").map { it to by[it].orEmpty() }
}

// The changes of the session in this folder, or a new session there, whose changes are then one press away.
internal fun Hub.showFolderChanges(cwd: String) {
    val there = store.state.value.live.filter { !it.archived && it.cwd == cwd }.maxByOrNull { it.lastActive }
    if (there == null) {
        newChat(cwd = cwd)
        notify("The merge has begun. Open Changes to choose the lines.")
        return
    }
    open(there.id)
    go(Place(CHANGES_ROUTE))
}

// The name of the folder of the open session, for the top of a page about it. A file with a whole path has its own.
@Composable
internal fun rememberFolder(hub: Hub, file: String = ""): String {
    val cwd by hub.store.state.select { st -> shownCwd(st).orEmpty() }
    val ws by hub.workspace.collectAsStateWithLifecycle()
    val far = file.takeIf { it.startsWith('/') }?.let(ws::folderOf)
    // Outside every project it is the file itself.
    return folderName(far?.takeIf { it != file } ?: ws.folderOf(cwd))
}
