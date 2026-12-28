package no.pradhan.agentview.nativeapp.sessions.all

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.delay
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.loadBin
import no.pradhan.agentview.nativeapp.app.hub.openNew
import no.pradhan.agentview.nativeapp.app.hub.refreshWorkspace
import no.pradhan.agentview.nativeapp.app.hub.searchMessages
import no.pradhan.agentview.nativeapp.app.nav.NoParts
import no.pradhan.agentview.nativeapp.chat.FindRequest
import no.pradhan.agentview.nativeapp.chat.MessageHit
import no.pradhan.agentview.nativeapp.chat.boldMatches
import no.pradhan.agentview.nativeapp.chat.messageQuery
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.sessions.ListLook
import no.pradhan.agentview.nativeapp.sessions.LookButtons
import no.pradhan.agentview.nativeapp.sessions.LookItems
import no.pradhan.agentview.nativeapp.sessions.SessionRows
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.sessions.sessionGroups
import no.pradhan.agentview.nativeapp.sessions.sign
import no.pradhan.agentview.nativeapp.ui.ChatSign
import no.pradhan.agentview.nativeapp.ui.FoldName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.RetryLoad
import no.pradhan.agentview.nativeapp.ui.RoundMenu
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.UNTITLED
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.ui.isoMillis

private const val TYPED_MS = 300L

// Where the search in what was said is.
internal enum class Said { Rest, Asking, Failed }

internal class Look(val hits: List<MessageHit> = emptyList(), val said: Said = Said.Rest, val retry: () -> Unit = {})

// All sessions: one page that finds any session by its name or by what was said in it, also an archived one. It
// archives and deletes those at rest and restores archived ones, one or several at once.
@Composable
internal fun AllChats(rows: SessionRows, look: ListLook, onBack: () -> Unit) {
    val hub = rows.hub
    val deeds = hub.archived
    var query by rememberSaveable { mutableStateOf("") }
    var seeking by rememberSaveable { mutableStateOf(false) }
    val found = rememberLook(rows, query)
    val bin by hub.bin.collectAsStateWithLifecycle()
    val every = remember(rows.live, rows.ws, bin) {
        everyChat(sessionGroups(rows.live, rows.ws), bin.orEmpty(), rows.ws)
    }
    val projects = remember(every) { every.sortedByDescending { it.at }.map { it.project }.distinct() }
    val shown = remember(every, found, query, look.filter, look.project) {
        found(every, found.hits, query, look.filter).filter { look.project == null || it.project == look.project }
    }
    LaunchedEffect(Unit) {
        hub.refreshWorkspace()
        hub.loadBin()
    }
    NoParts(hub)
    val read = rememberRead(rows, look.filter == Filter.Archived, query.isNotBlank())
    val picking = deeds.picked != null
    val leave = {
        seeking = false
        query = ""
    }
    BackHandler(seeking) { leave() }
    BackHandler(picking) { deeds.picked = null }
    Column(Modifier.fillMaxSize()) {
        when {
            picking -> PageTop("All sessions", "Pick sessions", { deeds.picked = null })
            seeking -> {
                WhereHeader(null, "Search", leave)
                SearchField(query, { query = it }, "Search sessions")
            }
            else -> PageTop("Code", "All sessions", onBack) {
                AllActions(hub, look, shown.any { it.rests }) { seeking = true }
            }
        }
        if (!picking) LookButtons(look, projects)
        Column(Modifier.weight(1f)) {
            if (picking) Picks(rows, shown) else Body(rows, read, shown, found, query, look, leave)
        }
        Foot(deeds, bin.orEmpty().map { it.sessionId })
    }
    deeds.question?.let { DeleteSheet(it, deeds::answer) }
}

@Composable
private fun PageTop(
    where: String,
    title: String,
    onBack: () -> Unit,
    actions: (@Composable RowScope.() -> Unit)? = null
) {
    WhereHeader(null, where, onBack, actions)
    LargeTitle(title)
}

@Composable
private fun AllActions(hub: Hub, look: ListLook, picks: Boolean, onSearch: () -> Unit) {
    val deeds = hub.archived
    val bin by hub.bin.collectAsStateWithLifecycle()
    RoundMenu("filter", "Filter") { close ->
        LookItems(look, close)
        if (!hub.readOnly && look.filter == Filter.Archived && bin.orEmpty().isNotEmpty()) {
            MenuSeparator()
            MenuItem("Delete all archived", "", {
                close()
                deeds.delete(null)
            }, danger = true, enabled = deeds.busy == null)
        }
    }
    RoundAction("search", "Search", onSearch)
    if (!hub.readOnly && picks) RoundAction("check", "Pick sessions", { deeds.picked = emptyList() })
}

// The sessions that can be picked, each with its project and age.
@Composable
private fun Picks(rows: SessionRows, shown: List<AnyChat>) {
    val deeds = rows.hub.archived
    val now = System.currentTimeMillis()
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
        items(shown.filter { it.rests }, key = { it.id }) { c ->
            ItemRow(
                c.title.ifBlank { UNTITLED },
                { if (deeds.busy == null) deeds.pick(c.id) },
                RowLead.Tick(c.id in deeds.picked.orEmpty()),
                line = "${folderName(c.project)} · ${usedAt(c.at, now)}"
            )
        }
        item(key = "note") { PageLine("Sessions that work or wait for you cannot be picked.") }
    }
}

// Whether the chats the page shows are read. Archived ones are only needed in Archived and in a search.
private enum class Read { Yes, Not, Failed }

@Composable
private fun rememberRead(rows: SessionRows, archived: Boolean, searching: Boolean): Read {
    val hub = rows.hub
    val read by hub.chatsRead.collectAsStateWithLifecycle()
    val failed by hub.chatsFailed.collectAsStateWithLifecycle()
    val bin by hub.bin.collectAsStateWithLifecycle()
    val binFailed by hub.binFailed.collectAsStateWithLifecycle()
    val chats = when {
        archived || read || rows.ws.saved.isNotEmpty() -> Read.Yes
        failed -> Read.Failed
        else -> Read.Not
    }
    val binned = when {
        bin != null || !archived && !searching -> Read.Yes
        binFailed -> Read.Failed
        else -> Read.Not
    }
    return maxOf(chats, binned)
}

// Asks the server which chats have the words, once you stop typing. The names show at once.
@Composable
internal fun rememberLook(rows: SessionRows, query: String): Look {
    var look by remember { mutableStateOf(Look()) }
    var turn by remember { mutableIntStateOf(0) }
    val words = messageQuery(query)
    LaunchedEffect(words, turn) {
        look = Look(said = if (words == null) Said.Rest else Said.Asking)
        if (words == null) return@LaunchedEffect
        delay(TYPED_MS)
        look = attempt { Look(rows.hub.searchMessages(words)) }.getOrElse { Look(said = Said.Failed) { turn++ } }
    }
    return look
}

@Composable
private fun Body(
    rows: SessionRows,
    read: Read,
    shown: List<AnyChat>,
    look: Look,
    query: String,
    list: ListLook,
    onClear: () -> Unit
) {
    val filter = list.filter
    val hub = rows.hub
    when {
        read == Read.Failed -> EmptyState("The sessions could not be loaded.", small = false) {
            RetryLoad({
                hub.refreshWorkspace(force = true)
                hub.loadBin()
            })
        }
        read == Read.Not -> Loading("Loading…", small = false)
        query.isNotBlank() -> Results(rows, shown, look, query, filter, onClear)
        shown.isEmpty() -> NoChats(rows, filter)
        else -> Groups(rows, shown, list)
    }
}

@Composable
private fun NoChats(rows: SessionRows, filter: Filter) = EmptyState(filter.nothing, small = false) {
    if (filter == Filter.All && !rows.hub.readOnly) {
        Button("New session", { rows.hub.openNew() })
    }
}

@Composable
private fun Groups(rows: SessionRows, shown: List<AnyChat>, look: ListLook) {
    // The groups you opened (true) or closed yourself.
    var folds by rememberSaveable(look.filter, look.byDay) { mutableStateOf(mapOf<String, Boolean>()) }
    val groups = remember(shown, look.byDay) {
        if (look.byDay) timeGroups(shown, System.currentTimeMillis()) { it.at } else projectGroups(shown)
    }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
        groups.forEachIndexed { i, g ->
            val open = folds[g.label] ?: g.open
            item(key = "group-$i-${g.label}") {
                FoldName(g.label, first = i == 0, open) { folds = folds + (g.label to !open) }
            }
            if (open) chats(rows, g.rows, look.filter, place = look.byDay && look.project == null)
        }
    }
}

private fun LazyListScope.chats(
    rows: SessionRows,
    list: List<AnyChat>,
    filter: Filter,
    query: String = "",
    place: Boolean = true
) = items(list, key = { it.id }) { c -> ChatRow(rows, c, filter, query, place = place) }

// What a search found, the last used first. The names stand there before what was said is searched.
@Composable
private fun Results(
    rows: SessionRows,
    shown: List<AnyChat>,
    look: Look,
    query: String,
    filter: Filter,
    onClear: () -> Unit
) = LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
    chats(rows, shown, filter, query)
    when {
        look.said == Said.Failed -> item(key = "failed") {
            EmptyState("What was said could not be searched.") { RetryLoad(look.retry) }
        }
        shown.isNotEmpty() -> Unit
        look.said == Said.Asking -> item(key = "asking") { Loading("Searching…") }
        else -> item(key = "none") { EmptyState("No session matches") { Button("Clear search", onClear) } }
    }
}

@Composable
internal fun ChatRow(
    rows: SessionRows,
    chat: AnyChat,
    filter: Filter,
    query: String,
    picks: Boolean = true,
    place: Boolean = true
) {
    val deeds = rows.hub.archived
    val archived = "Archived".takeIf { chat.archived && filter == Filter.All }
    val line = listOfNotNull(archived, chat.hit?.let { hitLine(it.text, query) }).joinToString(" · ")
    val canPick = picks && chat.rests && !rows.hub.readOnly
    ItemRow(
        chat.title.ifBlank { UNTITLED },
        { rows.open(chat, query) },
        chat.lead(),
        line = line.ifEmpty { null }?.let { boldMatches(it, query) },
        time = chat.age(place),
        onHold = if (canPick) ({ deeds.pick(chat.id) }) else null
    )
}

private fun AnyChat.age(place: Boolean): String {
    val at = usedAt(at, System.currentTimeMillis())
    return if (place && project.isNotEmpty()) "${folderName(project)} · $at" else at
}

private fun AnyChat.lead() =
    if (archived) RowLead.Icon("archive") else RowLead.Sign(state?.sign() ?: ChatSign.Quiet)

private fun SessionRows.open(chat: AnyChat, query: String) = when {
    chat.hit != null -> openSaved(chat.id, chat.hit.request(chat.id, query))
    chat.entry != null -> open(chat.entry)
    else -> openSaved(chat.id)
}

// Where the chat opens: at the message, which can be in a later session of the chat.
private fun MessageHit.request(chat: String, query: String) =
    FindRequest(chat, query.trim(), isoMillis(at).takeIf { it > 0 }, sessionId.takeIf { it != chat })

// At the foot: what it does now, why that failed, else what can be done with the picked chats.
@Composable
private fun Foot(deeds: ArchivedDeeds, archived: List<String>) {
    val picked = deeds.picked
    val failed = deeds.failed
    val busy = deeds.busy
    if (picked == null && failed == null && busy == null) return
    Row(
        Modifier.fillMaxWidth().heightIn(min = Tokens.touch)
            .padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
        horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
        verticalAlignment = Alignment.CenterVertically
    ) {
        when {
            busy != null -> Text(busy, style = Type.subheadline, color = palette.fgMuted)
            failed != null -> {
                Text(failed.why, Modifier.weight(1f), style = Type.subheadline, color = palette.err)
                Button("Retry", failed.retry, size = ButtonSize.Sm)
                IconBtn("close", "Close", { deeds.failed = null })
            }
            picked != null -> {
                val on = picked.isNotEmpty()
                Text("${picked.size} picked", Modifier.weight(1f), style = Type.body, color = palette.fg)
                if (on && archived.containsAll(picked)) {
                    Button("Restore", { deeds.restore(picked) }, variant = ButtonVariant.Plain)
                } else if (picked.none { it in archived }) {
                    Button("Archive", { deeds.archive(picked) }, variant = ButtonVariant.Plain, enabled = on)
                }
                Button("Delete", { deeds.delete(picked) }, variant = ButtonVariant.Danger, enabled = on)
            }
        }
    }
}

// Cancel is the main button, so that a quick tap deletes nothing.
@Composable
private fun DeleteSheet(asked: Asked, onAnswer: (Boolean) -> Unit) {
    val (title, text) = deleteQuestion(asked.ids?.size, asked.unmerged)
    Sheet({ onAnswer(false) }, title) {
        Text(text, Modifier.padding(bottom = Tokens.sp8), style = Type.body, color = palette.fgMuted)
        Button("Cancel", { onAnswer(false) }, variant = ButtonVariant.Filled, fill = true)
        Button("Delete for good", { onAnswer(true) }, variant = ButtonVariant.Danger, fill = true)
    }
}
