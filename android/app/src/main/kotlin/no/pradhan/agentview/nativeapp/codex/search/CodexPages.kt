package no.pradhan.agentview.nativeapp.codex.search

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.TabItem
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.delay
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.menu.FILES_ROUTE
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.bolded
import no.pradhan.agentview.nativeapp.codex.meetings.meetings
import no.pradhan.agentview.nativeapp.codex.overview.Hit
import no.pradhan.agentview.nativeapp.codex.overview.OVERDUE
import no.pradhan.agentview.nativeapp.codex.overview.TranscriptHit
import no.pradhan.agentview.nativeapp.codex.overview.saidRoute
import no.pradhan.agentview.nativeapp.codex.overview.searchAll
import no.pradhan.agentview.nativeapp.codex.overview.snippet
import no.pradhan.agentview.nativeapp.codex.overview.transcriptHits
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.PageTabs
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.rememberSettled

// The search of all of Mekk, with the words after a #.
const val SEARCH_ROUTE = "search"

private const val RECENT_SAVE_MS = 2000L
private const val ALL = "all"

// The words of the Search page and its scope chip, kept while a hit is open over it.
internal class SearchWords(queryS: MutableState<String>, scopeS: MutableState<String>) {
    var query by queryS
    var scope by scopeS

    fun ask(words: String) {
        query = words
        if (words.isBlank()) scope = ALL
    }

    // Puts a task filter in the words or takes it out. A kind without tasks would hide what it does.
    fun toggle(token: String) {
        if (!showsTasks(scope)) scope = ALL
        ask(toggleToken(query, token))
    }
}

// What the last searches were on this phone.
internal class SearchMemory(val recent: SearchRecent, val keep: (SearchRecent) -> Unit)

// Where a hit goes.
internal class SearchLinks(val task: (Row) -> Unit, val meeting: (Row) -> Unit, val route: (String) -> Unit)

// Personal only under Show All, then the task state (Overdue in the error colour), then the snippet.
@Composable
private fun hitMeta(h: Hit, all: Boolean, mark: String) = buildAnnotatedString {
    hitParts(h, all).forEachIndexed { i, p ->
        if (i > 0) append(" · ")
        if (p == OVERDUE && p == h.state) {
            withStyle(SpanStyle(color = palette.err)) { append(p) }
        } else if (p == h.snippet) {
            append(bolded(p, mark))
        } else {
            append(p)
        }
    }
}

private val FILTER_TOKEN = Regex("""(?<!\S)(is:|due:|@|#)\S+""", RegexOption.IGNORE_CASE)

// A recent query with its filter tokens (is:, due:, @, #) heavier than its words.
internal fun queryTitle(q: String) = buildAnnotatedString {
    append(q)
    FILTER_TOKEN.findAll(q).forEach {
        addStyle(SpanStyle(fontWeight = FontWeight.Medium), it.range.first, it.range.last + 1)
    }
}

@Composable
private fun rememberGroups(
    st: CodexState,
    profile: String?,
    settled: String,
    findSaid: suspend (String, String?) -> List<TranscriptHit>
): List<ScopeGroup> {
    val hits = remember(st.items, st.meetings, st.pages, st.facts, st.jobs, profile, settled) {
        searchAll(st, settled, profile)
    }
    val plain = remember(settled) { searchPlain(settled) }
    val said by produceState(emptyList<TranscriptHit>(), plain, profile) {
        value = emptyList()
        if (plain.isNotBlank()) value = runCatching { findSaid(plain, profile) }.getOrDefault(emptyList())
    }
    val transcripts = remember(st.meetings, said, profile, settled) {
        transcriptHits(st.meetings, said, profile, parseQuery(settled).people)
    }
    return listOf(
        ScopeGroup("tasks", "Tasks", hits.tasks),
        ScopeGroup("meetings", "Meetings", hits.meetings),
        ScopeGroup("transcripts", "Transcripts", transcripts),
        ScopeGroup("wiki", "Library", hits.wiki),
        ScopeGroup("jobs", "Routines", hits.jobs)
    )
}

// The key a hit is remembered by among the last opened; a claim counts as its page.
private fun openedKey(group: String, h: Hit): String? = when (group) {
    "tasks" -> "task:${h.row.key}"
    "meetings", "transcripts" -> "meeting:${h.row.key}"
    "jobs" -> "job:${h.row.key}"
    else -> if (h.row.table == "pages") {
        "wiki:${h.row.key}"
    } else {
        h.row.str("page_id")?.ifEmpty { null }?.let { "wiki:${h.row.profile}:$it" }
    }
}

// A search that found something is kept once you stop typing.
@Composable
private fun KeepSearch(memory: SearchMemory, settled: String, total: Int) {
    val latest by rememberUpdatedState(memory)
    LaunchedEffect(settled, total) {
        if (total > 0) {
            delay(RECENT_SAVE_MS)
            latest.keep(latest.recent.copy(queries = rememberQuery(latest.recent.queries, settled)))
        }
    }
}

// Opens a hit and keeps it and the words among the last ones.
private fun openHit(group: String, h: Hit, query: String, memory: SearchMemory, links: SearchLinks) {
    val r = memory.recent
    val opened = openedKey(group, h)?.let { rememberOpen(r.opened, it) } ?: r.opened
    memory.keep(SearchRecent(rememberQuery(r.queries, query), opened))
    when (group) {
        "tasks" -> links.task(h.row)
        "meetings" -> links.meeting(h.row)
        "transcripts" -> links.route(saidRoute(h.row.key, query))
        else -> h.route?.let(links.route)
    }
}

// Search over all of Mekk as you type: the sessions, then what Mordin has, then the files of the open session's
// folder. Before that it has what you used last.
@Composable
internal fun SearchPage(
    hub: Hub,
    st: CodexState,
    show: SearchShow,
    words: SearchWords,
    memory: SearchMemory,
    links: SearchLinks,
    onClose: () -> Unit
) {
    val query = words.query
    val settled = rememberSettled(query)
    val groups = rememberGroups(st, show.profile, settled, hub.meetings::searchTranscripts)
    val plain = remember(settled) { searchPlain(settled) }
    val total = groups.sumOf { it.hits.size }
    KeepSearch(memory, settled, total)

    val open = { group: String, h: Hit -> openHit(group, h, query, memory, links) }
    val opened = remember(memory.recent.opened, st.items, st.meetings, st.pages, st.jobs, show.profile) {
        openedHits(memory.recent.opened, st, show.profile)
    }
    var shown by remember(settled, words.scope) { mutableIntStateOf(SCOPE_PAGE) }
    var wide by remember(settled) { mutableStateOf(emptySet<String>()) }
    val code = rememberCodeHits(hub, query, settled)
    val sessions = if (query.isBlank()) 0 else code.sessions.size
    val scope = shownScope(groups, words.scope, sessions)
    Column(Modifier.fillMaxSize()) {
        SearchTop(show, words, onClose)
        Kinds(scopeTabs(groups, sessions), scope, show, words)
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
            if (query.isBlank()) return@LazyColumn beforeTyping(code, memory, words, opened, show, open)
            foundSessions(code, query, scope)
            val scoped = Scoped(groups, scope, shown, wide) { if (it == null) shown += SCOPE_PAGE else wide += it }
            found(scoped, first = sessions == 0) { g, h -> HitRow(h, show.profile == null, plain) { open(g, h) } }
            foundFiles(code.files.takeIf { scope == ALL }.orEmpty()) { hub.go(Place(FILES_ROUTE, it)) }
            nothing(query, total == 0 && settled == query && code.none)
        }
    }
}

// The filters that are on, then a tab for each kind that was found.
@Composable
private fun Kinds(tabs: List<Pair<String, String>>, scope: String, show: SearchShow, words: SearchWords) = Column {
    if (filtered(show, words)) FiltersOn(show, words)
    if (tabs.size > 1) PageTabs(tabs.map { (k, label) -> TabItem(k, label) }, scope) { words.scope = it }
}

private fun LazyListScope.nothing(query: String, none: Boolean) {
    if (none) item(key = "none") { EmptyState("Nothing found for “${query.trim()}”", small = false) }
}

private fun LazyListScope.beforeTyping(
    code: CodeHits,
    memory: SearchMemory,
    words: SearchWords,
    opened: List<Pair<String, Hit>>,
    show: SearchShow,
    open: (String, Hit) -> Unit
) {
    lastSearches(memory, words::ask)
    if (code.sessions.isNotEmpty() || opened.isNotEmpty()) {
        item(key = "opened") {
            GroupName("Recently opened", memory.recent.queries.isEmpty(), inset = Tokens.listPad)
        }
    }
    lastUsed(code)
    lastOpened(opened, show.profile == null, open)
}

// What was found and how much of it shows: of one kind a page more at a time, on All the kinds in `wide` whole. more
// gets the kind to show whole, or null for a page more.
private class Scoped(
    val groups: List<ScopeGroup>,
    val scope: String,
    val shown: Int,
    val wide: Set<String>,
    val more: (String?) -> Unit
)

private fun LazyListScope.found(found: Scoped, first: Boolean, row: @Composable (String, Hit) -> Unit) {
    val all = found.scope == ALL
    val groups = found.groups.filter { it.hits.isNotEmpty() && (all || it.key == found.scope) }
    groups.forEachIndexed { i, g ->
        val most = if (!all) found.shown else if (g.key in found.wide) g.hits.size else GROUP_CAP
        if (all) item(key = "head:${g.key}") { GroupName(g.label, first && i == 0, inset = Tokens.listPad) }
        items(g.hits.take(most)) { row(g.key, it) }
        val left = g.hits.size - most
        if (left > 0) {
            item(key = "more:${g.key}") {
                MoreRow("Show $left more", { found.more(g.key.takeIf { all }) }, start = Tokens.listPad)
            }
        }
    }
}

private fun LazyListScope.lastSearches(memory: SearchMemory, onQuery: (String) -> Unit) {
    val queries = memory.recent.queries
    if (queries.isEmpty()) return
    item(key = "recent") { GroupName("Last searches", first = true, inset = Tokens.listPad) }
    items(queries, key = { "recent-$it" }) { q -> ItemRow(queryTitle(q), { onQuery(q) }, RowLead.Icon("search")) }
    item(key = "clear") {
        MoreRow("Clear", { memory.keep(clearQueries(memory.recent)) }, start = Tokens.listPad)
    }
}

// The groups of the kinds that openedHits names.
private val OPENED_GROUP = mapOf("task" to "tasks", "meeting" to "meetings", "wiki" to "wiki", "job" to "jobs")

private fun LazyListScope.lastOpened(
    opened: List<Pair<String, Hit>>,
    profiles: Boolean,
    open: (String, Hit) -> Unit
) = items(opened, key = { (kind, h) -> "opened-$kind:${h.row.key}" }) { (kind, h) ->
    HitRow(h, profiles, "") { open(OPENED_GROUP.getValue(kind), h) }
}

@Composable
private fun HitRow(h: Hit, all: Boolean, plain: String, onOpen: () -> Unit) {
    val muted = palette.fgMuted
    val title = buildAnnotatedString {
        if (h.done) withStyle(SpanStyle(muted)) { append(bolded(h.title, plain)) } else append(bolded(h.title, plain))
    }
    ItemRow(title, onOpen, RowLead.None, line = hitMeta(h, all, plain).takeIf { it.isNotEmpty() })
}
