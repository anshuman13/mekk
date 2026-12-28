package no.pradhan.agentview.nativeapp.codex.wiki

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.MenuEntries
import io.github.anshuman13.tilework.MenuEntry
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.SwipeAction
import io.github.anshuman13.tilework.TextDialog
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.plural
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.PageAsk
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.bolded
import no.pradhan.agentview.nativeapp.codex.liveRows
import no.pradhan.agentview.nativeapp.codex.pageTitle
import no.pradhan.agentview.nativeapp.codex.search.parseQuery
import no.pradhan.agentview.nativeapp.codex.tasks.matchesProfile
import no.pradhan.agentview.nativeapp.sessions.matchesWords
import no.pradhan.agentview.nativeapp.sessions.queryWords
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.ui.itemGroup
import no.pradhan.agentview.nativeapp.ui.swipeMenu

private const val PAGES_SHOWN = 5
private const val LAST_SHOWN = 5
private const val HITS_SHOWN = 20
private const val PAGE_TITLE_MAX = 120

// Where the Library's rows lead; ask sends a question to a new chat, null when it cannot.
class LibraryNav(
    val back: () -> Unit,
    val open: (Row) -> Unit,
    val claim: (Row) -> Unit,
    val review: () -> Unit,
    val ask: ((String) -> Unit)?
)

// The sheet the header's menus asked for.
class LibrarySheets(val shown: PageAsk?, val shows: LibraryShows, val show: (PageAsk?) -> Unit)

// What the dots of the list add to it: the facts that may be old, and the pages that were put away.
class LibraryShows(val old: Boolean, val away: Boolean, val onOld: () -> Unit, val onAway: () -> Unit)

private class LibraryRows(
    val pages: List<Row>,
    val facts: List<Row>,
    val notes: List<Row>,
    val sections: List<WikiSection>,
    val latest: Map<String?, Row>,
    val last: List<Row>,
    val changes: Map<String, Long>
)

@Composable
private fun rememberLibraryRows(st: CodexState, profile: String?): LibraryRows {
    val pages = remember(st.pages, profile) { st.pages.filter { matchesProfile(profile, it) } }
    val facts = remember(st.facts, profile) { st.facts.filter { matchesProfile(profile, it) } }
    val notes = remember(st.items, profile) {
        st.items.filter { !it.deleted && it.status == "note" && matchesProfile(profile, it) }
            .sortedByDescending { it.updatedAt }
    }
    return remember(pages, facts, notes) {
        val changes = pageChanges(pages, facts)
        val last = changedPages(pages, changes, LAST_SHOWN)
        LibraryRows(pages, facts, notes, wikiSections(pages), latestClaims(facts), last, changes)
    }
}

// What the rows of the Library need. actions is null when nothing can be changed.
private class LibraryCtx(
    val rows: LibraryRows,
    val now: Long,
    val actions: TaskActions,
    val readOnly: Boolean,
    val nav: LibraryNav,
    val folds: Folds
) {
    val change get() = actions.takeUnless { readOnly }
}

// The Library: the facts that wait for a yes, the pages that changed last and all pages by group. A search lists what
// it finds instead.
@Composable
fun WikiIndexPage(
    st: CodexState,
    profile: String?,
    now: Long,
    actions: TaskActions,
    readOnly: Boolean,
    nav: LibraryNav,
    sheets: LibrarySheets,
    modifier: Modifier = Modifier
) {
    val shows = sheets.shows
    var query by rememberSaveable { mutableStateOf<String?>(null) }
    var opened by rememberSaveable(query.isNullOrBlank()) { mutableStateOf(emptyList<String>()) }
    var note by remember { mutableStateOf<Row?>(null) }
    val rows = rememberLibraryRows(st, profile)
    val c = LibraryCtx(rows, now, actions, readOnly, nav, Folds(opened) { opened += it })
    val ask = nav.ask?.let { send -> { q: String -> send(wikiAskText(q, rows.pages, rows.facts, null, now)) } }
    val old = remember(rows, st.meetings, shows.old) {
        if (shows.old) mayBeOld(rows, st.meetings, now) else null
    }
    BackHandler(query != null) { query = null }
    Column(modifier.fillMaxSize()) {
        LibraryHeader(query, { query = it }, c, sheets)
        LazyColumn(Modifier.fillMaxWidth()) {
            val words = query.orEmpty()
            if (words.isBlank()) {
                item(key = "title") { LargeTitle("Library") }
                waitsRow(reviewProposals(rows.facts).size, nav.review)
                pageSections(c)
                old?.let { oldFacts(it, c) }
                if (shows.away) hitGroup("Put away", archivedPages(rows.pages), c.folds) { AwayRow(it, c) }
            } else {
                foundRows(words, findInLibrary(rows, words), c, ask) { note = it }
            }
            item(key = "end") { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
        }
    }
    LibrarySheet(rows, sheets, LibraryDo(actions, ask, nav.open), profile, now, readOnly) { note = it }
    note?.let { NoteSheet(it, actions) { note = null } }
}

@Composable
private fun LibraryHeader(
    query: String?,
    onQuery: (String?) -> Unit,
    c: LibraryCtx,
    sheets: LibrarySheets
) = Column {
    val finding = query != null
    WhereHeader(null, if (finding) "Library" else "", if (finding) ({ onQuery(null) }) else c.nav.back) {
        if (!finding) RoundAction("search", "Search", { onQuery("") })
        if (!c.readOnly) RoundAction("plus", "New page", { sheets.show(PageAsk.NewPage) })
        RoundMore { close -> MenuEntries(libraryEntries(sheets, c.nav.ask != null), close) }
    }
    if (query != null) SearchField(query, onQuery, "Search the Library", focus = true)
}

private fun LazyListScope.foundRows(
    query: String,
    found: Found,
    c: LibraryCtx,
    ask: ((String) -> Unit)?,
    onNote: (Row) -> Unit
) {
    if (found.none) item(key = "nothing") { NothingFound(query, ask?.let { send -> { send(query.trim()) } }) }
    hitGroup("Facts", found.hits.claims, c.folds) { ClaimHit(it, found, c.now, c.nav.claim) }
    hitGroup("Pages", found.hits.pages, c.folds) { PageHit(it, query, found.words, c.nav.open) }
    hitGroup("Notes", found.notes, c.folds) { NoteRow(it, c.now, c.actions, c.readOnly, onNote) }
    hitGroup("Put away", found.archived, c.folds) { AwayRow(it, c) }
}

@Composable
private fun AwayRow(p: Row, c: LibraryCtx) = ArchivedRow(p, c.now, c.actions, c.readOnly, c.nav.open)

// The groups that show all their rows.
private class Folds(private val opened: List<String>, val open: (String) -> Unit) {
    fun has(group: String) = group in opened
}

private class Found(
    val words: String,
    val hits: WikiHits,
    val titles: Map<String, String>,
    val notes: List<Row>,
    val archived: List<Row>
) {
    val none get() = hits.pages.isEmpty() && hits.claims.isEmpty() && notes.isEmpty() && archived.isEmpty()
}

private fun findInLibrary(rows: LibraryRows, query: String): Found {
    val words = queryWords(query)
    return Found(
        parseQuery(query).words.joinToString(" "),
        searchWiki(rows.pages, rows.facts, query),
        rows.pages.associate { it.id to pageTitle(it) },
        if (words.isEmpty()) emptyList() else rows.notes.filter { matchesWords(words, it.title, it.text) },
        searchArchived(rows.pages, query)
    )
}

private fun libraryEntries(sheets: LibrarySheets, asks: Boolean) = listOfNotNull(
    MenuEntry("Ask the Library", "sparkle") { sheets.show(PageAsk.AskLibrary) }.takeIf { asks },
    MenuEntry("Notes", "note") { sheets.show(PageAsk.Notes) },
    MenuEntry(
        if (sheets.shows.old) "Hide what may be old" else "Show what may be old",
        "history",
        onClick = sheets.shows.onOld
    ),
    MenuEntry(
        if (sheets.shows.away) "Hide put away pages" else "Show put away pages",
        "archive",
        onClick = sheets.shows.onAway
    )
)

private fun LazyListScope.waitsRow(waiting: Int, onReview: () -> Unit) {
    if (waiting == 0) return
    val waits = if (waiting == 1) "waits" else "wait"
    item(key = "review") {
        ItemRow("${plural(waiting, "fact")} $waits for your yes", onReview, RowLead.Icon("checklist"))
    }
}

private class OldFacts(val stale: List<Row>, val changed: List<Drift>)

private fun mayBeOld(rows: LibraryRows, meetings: List<Row>, now: Long) = OldFacts(
    staleFacts(pageFacts(rows.facts), rows.pages, meetings, now),
    driftFacts(rows.facts, rows.pages, meetings, now)
)

private fun LazyListScope.oldFacts(old: OldFacts, c: LibraryCtx) {
    val (now, actions) = c.now to c.change
    val titles = c.rows.pages.associate { it.id to pageTitle(it) }
    if (old.stale.isEmpty() && old.changed.isEmpty()) {
        item(key = "no-old") { EmptyState("No fact is old") }
    }
    if (old.stale.isNotEmpty()) item(key = "stale") { GroupName("May be old", first = false) }
    items(old.stale, key = { "stale:${it.key}" }) { f ->
        val still = SwipeAction("Still true", "check") {
            actions?.change(f, mapOf("at" to System.currentTimeMillis()), "Checked today")
        }
        val gone = SwipeAction("Not true any more", "archive") {
            actions?.change(f, mapOf("state" to "retired"), "Moved under what was true before")
        }
        ItemRow(
            f.str("text").orEmpty(),
            { c.nav.claim(f) },
            RowLead.None,
            line = titles[f.str("page_id")],
            time = f.long("at")?.let { agoShortText(it, now) },
            start = still.takeIf { actions != null },
            end = gone.takeIf { actions != null },
            menu = swipeMenu(listOf(still, gone)).takeIf { actions != null }
        )
    }
    if (old.changed.isNotEmpty()) {
        item(key = "changed") { GroupName("A later decision may have changed them", first = false) }
    }
    items(old.changed, key = { "changed:${it.fact.key}" }) { d ->
        val line = driftMeta(d, titles[d.fact.str("page_id")], now)
        ItemRow(d.fact.str("text").orEmpty(), { c.nav.claim(d.fact) }, RowLead.None, line = line)
    }
}

// The overview first, then what changed last and each group.
private fun LazyListScope.pageSections(c: LibraryCtx) {
    val rows = c.rows
    val overview = liveRows(rows.pages).firstOrNull { it.str("section") == "overview" }
    if (overview != null) {
        item(key = overview.key) {
            PageRow(overview, c)
        }
    }
    if (overview == null && rows.sections.isEmpty()) {
        item(key = "none") {
            EmptyState(
                "Nothing in the Library yet",
                hint = "What you decide in meetings and Slack collects here, once you have said yes to it.",
                small = false
            )
        }
    }
    if (rows.last.isNotEmpty()) item(key = "last") { GroupName("Changed last", first = true) }
    items(rows.last, key = { "last:${it.key}" }) { PageRow(it, c) }
    rows.sections.forEach { s ->
        itemGroup(
            s.name,
            s.pages,
            { it.key },
            open = c.folds.has(s.name),
            onOpen = { c.folds.open(s.name) },
            limit = PAGES_SHOWN,
            start = Tokens.listPad
        ) { PageRow(it, c) }
    }
}

// A page with the newest thing it says, and when that was.
@Composable
private fun PageRow(p: Row, c: LibraryCtx) {
    val actions = c.change.takeIf { p.str("section") != "overview" }
    val newest = c.rows.latest[p.id]
    val away: (@Composable ColumnScope.(() -> Unit) -> Unit) = { close ->
        MenuItem("Put away", "archive", {
            close()
            actions?.change(p, mapOf("state" to "retired"), "${pageTitle(p)} is put away")
        })
    }
    ItemRow(
        pageTitle(p),
        { c.nav.open(p) },
        RowLead.None,
        line = newest?.str("text")?.trim() ?: p.str("summary"),
        time = c.rows.changes[p.key]?.takeIf { it > 0 }?.let { agoShortText(it, c.now) },
        menu = away.takeIf { actions != null }
    )
}

private fun LazyListScope.hitGroup(title: String, rows: List<Row>, folds: Folds, row: @Composable (Row) -> Unit) =
    itemGroup(
        title,
        rows,
        { "$title:${it.key}" },
        open = folds.has(title),
        onOpen = { folds.open(title) },
        limit = HITS_SHOWN,
        start = Tokens.listPad,
        row = row
    )

@Composable
private fun PageHit(p: Row, query: String, words: String, onOpen: (Row) -> Unit) {
    val summary = wikiCardSummary(p, query)
    val line = if (summary.marked) summary.text?.let { bolded(it, words) } else summary.text
    ItemRow(bolded(pageTitle(p), words), { onOpen(p) }, RowLead.None, line = line)
}

@Composable
private fun ClaimHit(f: Row, found: Found, now: Long, onClaim: (Row) -> Unit) = ItemRow(
    bolded(f.str("text").orEmpty(), found.words),
    { onClaim(f) },
    RowLead.None,
    line = f.str("page_id")?.let { found.titles[it] } ?: "Memory",
    time = f.long("at")?.let { agoShortText(it, now) }
)

@Composable
private fun NothingFound(query: String, onAsk: (() -> Unit)?) = EmptyState(
    "Nothing matches “$query”",
    hint = onAsk?.let { "Ask sends it to a new session with every fact" },
    action = onAsk?.let { ask -> { Button("Ask the Library", ask) } }
)

// What the sheets can do.
private class LibraryDo(val actions: TaskActions, val ask: ((String) -> Unit)?, val open: (Row) -> Unit)

@Composable
private fun LibrarySheet(
    rows: LibraryRows,
    sheets: LibrarySheets,
    to: LibraryDo,
    profile: String?,
    now: Long,
    readOnly: Boolean,
    onNote: (Row) -> Unit
) {
    val close = { sheets.show(null) }
    val target = proposalProfile(null, profile)
    when (sheets.shown) {
        PageAsk.NewPage -> {
            val make = { title: String ->
                newPage(title, "Pages", nextPageSort(rows.sections), target, System.currentTimeMillis())?.let {
                    to.actions.create(it, "The page is made")
                    to.open(it)
                } ?: Unit
            }
            TextDialog("New page", "", "Make the page", make, close, maxLength = PAGE_TITLE_MAX)
        }
        PageAsk.Notes -> NotesSheet(rows.notes, now, to.actions, target, readOnly, close, onNote)
        PageAsk.AskLibrary ->
            to.ask?.let {
                ClaimTextSheet("Ask the Library", "", "Ask", close, "What do you want to know?", onSave = it)
            }
        PageAsk.NewRoutine, null -> {}
    }
}
