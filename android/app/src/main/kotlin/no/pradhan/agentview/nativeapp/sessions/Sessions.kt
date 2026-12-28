package no.pradhan.agentview.nativeapp.sessions

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.PullToRefresh
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Tokens
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.Tab
import no.pradhan.agentview.nativeapp.app.away.rememberMacAway
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.openNew
import no.pradhan.agentview.nativeapp.app.hub.refreshWorkspace
import no.pradhan.agentview.nativeapp.app.nav.Framed
import no.pradhan.agentview.nativeapp.app.nav.PageFrame
import no.pradhan.agentview.nativeapp.app.nav.RootBox
import no.pradhan.agentview.nativeapp.app.nav.RootHeader
import no.pradhan.agentview.nativeapp.sessions.all.AllChats
import no.pradhan.agentview.nativeapp.sessions.all.Filter
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RetryLoad
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.RowText
import no.pradhan.agentview.nativeapp.ui.UNTITLED

// Sessions: the last ones of each project.
@Composable
fun SessionsScreen(hub: Hub, onOpen: () -> Unit, modifier: Modifier = Modifier) {
    val dialogs = remember { SessionDialogs() }
    var all by rememberSaveable { mutableStateOf(false) }
    val look = rememberSaveable(saver = ListLook.Saver) { ListLook() }
    val rows = rememberSessionRows(hub, dialogs, onOpen)
    val offline = rememberMacAway(hub)
    LaunchedEffect(Unit) { hub.refreshWorkspace() }
    // Archived ones are only on the page of all.
    LaunchedEffect(look.filter) { if (look.filter == Filter.Archived) all = true }
    val back = {
        all = false
        if (look.filter == Filter.Archived) look.filter = Filter.All
    }
    BackHandler(all) { back() }
    Box(modifier.fillMaxSize()) {
        if (all) {
            AllChats(rows, look, back)
        } else {
            val top = @Composable { RootHeader(hub, Tab.Sessions, filter = { close -> LookItems(look, close) }) }
            Framed(PageFrame({ top() }, { RootBox(hub, Tab.Sessions.part) })) {
                SessionsBody(rows, look, offline) { all = true }
            }
        }
    }
    ShownDialog(rows)
}

@Composable
private fun SessionsBody(
    rows: SessionRows,
    look: ListLook,
    offline: Boolean,
    modifier: Modifier = Modifier,
    onAll: () -> Unit
) {
    val hub = rows.hub
    val read by hub.chatsRead.collectAsStateWithLifecycle()
    val failed by hub.chatsFailed.collectAsStateWithLifecycle()
    var refreshing by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val refresh: () -> Unit = {
        scope.launch {
            refreshing = true
            hub.refreshWorkspace(force = true)?.join()
            refreshing = false
        }
    }
    val groups = remember(rows.live, rows.ws) { sessionGroups(rows.live, rows.ws) }
    PullToRefresh(refreshing, refresh, modifier) {
        when {
            groups.all.isNotEmpty() -> Chats(rows, groups, look, refresh.takeIf { failed && !offline }, onAll)
            offline -> OfflineChats(rows)
            failed -> LoadFailed(refresh)
            read -> NoChats(rows)
            else -> Loading("Loading…", small = false)
        }
    }
}

// With onRetry only the open chats are there: the saved ones did not load.
@Composable
private fun Chats(
    rows: SessionRows,
    groups: SessionGroups,
    look: ListLook,
    onRetry: (() -> Unit)?,
    onAll: () -> Unit
) = Column {
    val projects = remember(groups) { groups.projects() }
    val list = remember(groups, look.project, look.filter, look.byDay) {
        listGroups(groups, look.project, look.filter, look.byDay, System.currentTimeMillis())
    }
    LookButtons(look, projects)
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
        list.forEachIndexed { i, g ->
            item(key = "group-${g.project ?: g.label}") { GroupName(g.label, first = i == 0, inset = Tokens.listPad) }
            items(g.rows, key = { it.key }) { rows.Listed(it, place = look.byDay && look.project == null) }
            if (g.more && g.project != null) {
                item(key = "more-${g.project}") {
                    PageLink("All in ${g.label}") {
                        look.project = g.project
                        onAll()
                    }
                }
            }
        }
        if (list.isEmpty()) item(key = "nothing") { EmptyState(look.filter.nothing) }
        if (onRetry != null) item(key = "failed") { LoadFailed(onRetry, small = true) }
        item(key = "all") {
            GroupName(null, first = list.isEmpty())
            ItemRow("All sessions", onAll, RowLead.Icon("history"))
        }
    }
}

// Each group under its name. One without rows is not shown.
internal fun LazyListScope.chatGroups(
    groups: List<Pair<String, List<SessionEntry>>>,
    row: @Composable (SessionEntry) -> Unit
) = groups.filter { it.second.isNotEmpty() }.forEachIndexed { i, (name, list) ->
    item(key = "group-$name") { GroupName(name, first = i == 0, inset = Tokens.listPad) }
    items(list, key = { it.key }) { row(it) }
}

// To a page with more chats, from the edge where the headings start.
@Composable
private fun PageLink(text: String, onClick: () -> Unit) = MoreRow(text, onClick, start = Tokens.listPad)

// One you put off can be answered from its row.
@Composable
private fun SessionRows.Listed(e: SessionEntry, place: Boolean) = Column {
    Row(e, place)
    if (e.state == ChatState.Later && !hub.readOnly) {
        val pad = Modifier.padding(start = RowText, bottom = Tokens.sp6)
        Button("Answer now", { answerNow(e) }, pad, size = ButtonSize.Sm)
    }
}

@Composable
private fun NoChats(rows: SessionRows) = EmptyState("No sessions yet", small = false) {
    Button("New session", { rows.hub.openNew() })
}

@Composable
private fun LoadFailed(onRetry: () -> Unit, small: Boolean = false) =
    EmptyState("The sessions could not be loaded.", small = small) { RetryLoad(onRetry) }

// Without the server: the chats this phone keeps a copy of.
@Composable
private fun OfflineChats(rows: SessionRows) {
    val saved = remember { rows.hub.savedChats() }
    if (saved.isEmpty()) return EmptyState("No sessions are saved on this phone", small = false)
    LazyColumn(Modifier.fillMaxSize()) {
        item(key = "saved") { SectionHeader("Saved on this phone") }
        items(saved, key = { it.first }) { (id, title) ->
            ItemRow(title.ifBlank { UNTITLED }, {
                rows.hub.open(id)
                rows.onOpen()
            }, RowLead.Blank)
        }
    }
}
