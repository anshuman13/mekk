package no.pradhan.agentview.nativeapp.sessions

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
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
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.PullToRefresh
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Tokens
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.Tab
import no.pradhan.agentview.nativeapp.app.away.rememberMacAway
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.openNew
import no.pradhan.agentview.nativeapp.app.hub.refreshWorkspace
import no.pradhan.agentview.nativeapp.app.nav.NoParts
import no.pradhan.agentview.nativeapp.app.nav.RootPage
import no.pradhan.agentview.nativeapp.folders.folderPlace
import no.pradhan.agentview.nativeapp.sessions.all.AllChats
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RetryLoad
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.RowText
import no.pradhan.agentview.nativeapp.ui.UNTITLED

// Where you are in Sessions: its list is the start, and a page you open is put on top.
private const val ALL = "all"
private const val NEEDS = "needs"

// Sessions: first what needs you, then the pinned chats, those at work and the earlier ones.
@Composable
fun SessionsScreen(hub: Hub, onOpen: () -> Unit, modifier: Modifier = Modifier) {
    val dialogs = remember { SessionDialogs() }
    var pages by rememberSaveable { mutableStateOf(listOf<String>()) }
    val rows = rememberSessionRows(hub, dialogs, onOpen)
    val offline = rememberMacAway(hub)
    LaunchedEffect(Unit) { hub.refreshWorkspace() }
    val back = { pages = pages.dropLast(1) }
    BackHandler(pages.isNotEmpty()) { back() }
    Box(modifier.fillMaxSize()) {
        when (pages.lastOrNull()) {
            null -> RootPage(hub, Tab.Sessions) { SessionsBody(rows, offline) { pages = pages + it } }
            NEEDS -> Column { NeedsPage(rows, back) }
            else -> AllChats(rows, back)
        }
    }
    ShownDialog(rows)
}

@Composable
private fun SessionsBody(
    rows: SessionRows,
    offline: Boolean,
    modifier: Modifier = Modifier,
    onPage: (String) -> Unit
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
    val list = remember(rows.live, rows.ws) { chatList(sessionGroups(rows.live, rows.ws), System.currentTimeMillis()) }
    PullToRefresh(refreshing, refresh, modifier) {
        when {
            !list.empty -> Chats(rows, list, refresh.takeIf { failed && !offline }, onPage)
            offline -> OfflineChats(rows)
            failed -> LoadFailed(refresh)
            read -> NoChats(rows)
            else -> Loading("Loading…", small = false)
        }
    }
}

// With onRetry only the open chats are there: the saved ones did not load.
@Composable
private fun Chats(rows: SessionRows, list: ChatList, onRetry: (() -> Unit)?, onPage: (String) -> Unit) =
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
        chatGroups(list.groups) { rows.Listed(it) }
        if (list.needs.more) item(key = "more-needs") { PageLink("All that need you") { onPage(NEEDS) } }
        items(list.projects, key = { "more-$it" }) {
            PageLink("All in ${folderName(it)}") { rows.hub.go(folderPlace(it)) }
        }
        if (onRetry != null) item(key = "failed") { LoadFailed(onRetry, small = true) }
        item(key = "all") { PageLink("All chats") { onPage(ALL) } }
    }

private val ChatList.groups get() =
    listOf("Needs you" to needs.rows, "Pinned" to pinned, "Working" to working, "Earlier" to earlier)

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
private fun SessionRows.Listed(e: SessionEntry) = Column {
    Row(e)
    if (e.state == ChatState.Later && !hub.readOnly) {
        val pad = Modifier.padding(start = RowText, bottom = Tokens.sp6)
        Button("Answer now", { answerNow(e) }, pad, size = ButtonSize.Sm)
    }
}

// Every chat that waits, longest first.
@Composable
private fun ColumnScope.NeedsPage(rows: SessionRows, onBack: () -> Unit) {
    val waiting = remember(rows.live, rows.ws) { sessionGroups(rows.live, rows.ws).waiting() }
    NoParts(rows.hub)
    PageHeader("Needs you", onBack = onBack)
    if (waiting.isEmpty()) return EmptyState("Nothing needs you", small = false)
    LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
        items(waiting, key = { it.key }) { rows.Row(it) }
    }
}

@Composable
private fun NoChats(rows: SessionRows) = EmptyState("No sessions yet", small = false) {
    Button("New session", { rows.hub.openNew() })
}

@Composable
private fun LoadFailed(onRetry: () -> Unit, small: Boolean = false) =
    EmptyState("The chats could not be loaded.", small = small) { RetryLoad(onRetry) }

// Without the server: the chats this phone keeps a copy of.
@Composable
private fun OfflineChats(rows: SessionRows) {
    val saved = remember { rows.hub.savedChats() }
    if (saved.isEmpty()) return EmptyState("No chats are saved on this phone", small = false)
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
