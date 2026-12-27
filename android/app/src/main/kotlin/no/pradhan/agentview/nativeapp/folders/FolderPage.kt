package no.pradhan.agentview.nativeapp.folders

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.TabItem
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.chatPlace
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.refreshWorkspace
import no.pradhan.agentview.nativeapp.app.menu.CHANGES_ROUTE
import no.pradhan.agentview.nativeapp.app.menu.FILES_ROUTE
import no.pradhan.agentview.nativeapp.app.menu.featureOf
import no.pradhan.agentview.nativeapp.app.nav.Framed
import no.pradhan.agentview.nativeapp.app.nav.PageFrame
import no.pradhan.agentview.nativeapp.app.nav.SessionPill
import no.pradhan.agentview.nativeapp.app.shownFeature
import no.pradhan.agentview.nativeapp.sessions.SessionDialogs
import no.pradhan.agentview.nativeapp.sessions.ShownDialog
import no.pradhan.agentview.nativeapp.sessions.chatGroups
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.sessions.inProject
import no.pradhan.agentview.nativeapp.sessions.rememberSessionRows
import no.pradhan.agentview.nativeapp.sessions.sessionGroups
import no.pradhan.agentview.nativeapp.ui.FolderHeader
import no.pradhan.agentview.nativeapp.ui.PageTabs
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.workspace.ChangesScreen
import no.pradhan.agentview.nativeapp.workspace.FilesScreen

private enum class FolderView(val label: String, val feature: String?) {
    Sessions("Sessions", null),
    Files("Files", FILES_ROUTE),
    Changes("Changes", CHANGES_ROUTE)
}

// A folder: its sessions, its files and what is not committed, and the box for a new session in it.
@Composable
internal fun FolderPage(hub: Hub, folder: String, onBack: () -> Unit) {
    var shown by rememberSaveable(folder) { mutableStateOf(FolderView.Sessions) }
    val hidden by hub.hiddenFeatures.collectAsStateWithLifecycle()
    val views = FolderView.entries.filter { v -> v.feature?.let { shownFeature(featureOf(it), hidden) } != false }
    val frame = PageFrame(
        top = { menu ->
            Column {
                FolderHeader(folderName(folder), onBack, menu?.let { items -> { RoundMore(items) } })
                PageTabs(
                    views.map { TabItem(it.name, it.label) },
                    shown.name,
                    { shown = FolderView.valueOf(it) }
                )
            }
        },
        foot = { SessionPill(hub, "New session in ${folderName(folder)}", folder) }
    )
    when (shown) {
        FolderView.Sessions -> FolderSessions(hub, folder, frame)
        FolderView.Files -> InFolder(hub, folder, frame) { FilesScreen(hub, onBack, frame = frame) }
        FolderView.Changes -> InFolder(hub, folder, frame) { ChangesScreen(hub, onBack, frame) }
    }
}

// The files and the changes are those of the open chat, so one of this folder is opened first.
@Composable
private fun InFolder(hub: Hub, folder: String, frame: PageFrame, content: @Composable () -> Unit) {
    val ws by hub.workspace.collectAsStateWithLifecycle()
    val cwd by hub.store.state.select { st ->
        st.session?.cwd ?: st.live.firstOrNull { it.id == st.shownId }?.cwd.orEmpty()
    }
    val here = cwd.isNotEmpty() && ws.folderOf(cwd) == folder
    var none by remember(folder) { mutableStateOf(false) }
    LaunchedEffect(folder, here) { if (!here) none = !hub.openIn(folder) }
    if (here) return content()
    Framed(frame) {
        if (none) {
            EmptyState("No sessions here yet", hint = "The files show once a session was here.", small = false)
        } else {
            Loading("Loading\u2026", small = false)
        }
    }
}

@Composable
private fun FolderSessions(hub: Hub, folder: String, frame: PageFrame) {
    val dialogs = remember { SessionDialogs() }
    val rows = rememberSessionRows(hub, dialogs) { hub.go(hub.chatPlace(hub.store.wanted)) }
    LaunchedEffect(Unit) { hub.refreshWorkspace() }
    val list = remember(rows.live, rows.ws, folder) { folderList(sessionGroups(rows.live, rows.ws).inProject(folder)) }
    Framed(frame) {
        if (list.all { it.second.isEmpty() }) {
            EmptyState("No sessions yet", small = false)
        } else {
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
                chatGroups(list) { rows.Row(it, place = false) }
            }
        }
    }
    ShownDialog(rows)
}
