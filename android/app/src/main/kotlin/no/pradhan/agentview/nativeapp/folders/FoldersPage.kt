package no.pradhan.agentview.nativeapp.folders

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.app.Tab
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.refreshWorkspace
import no.pradhan.agentview.nativeapp.app.nav.RootPage
import no.pradhan.agentview.nativeapp.chat.start.projectsByUse
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.select

// Every project of the Mac, the one used last first.
@Composable
internal fun FoldersPage(hub: Hub) {
    val live by hub.store.state.select { it.live }
    val ws by hub.workspace.collectAsStateWithLifecycle()
    val read by hub.chatsRead.collectAsStateWithLifecycle()
    val folders = remember(live, ws) { projectsByUse(live, ws) }
    val twice = remember(folders) { folders.groupBy { it.name }.filterValues { it.size > 1 }.keys }
    LaunchedEffect(Unit) { hub.refreshWorkspace() }
    RootPage(hub, Tab.Folders) {
        if (folders.isEmpty()) {
            if (read) EmptyState("No folders", small = false) else Loading("Loading\u2026", small = false)
            return@RootPage
        }
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = Tokens.sp4, bottom = Tokens.sp16)) {
            items(folders, key = { it.cwd }) { r ->
                ItemRow(
                    r.name,
                    { hub.go(folderPlace(r.cwd)) },
                    RowLead.Icon("folder"),
                    line = r.cwd.takeIf { r.name in twice },
                    time = changedFiles(r.dirty)
                )
            }
        }
    }
}
