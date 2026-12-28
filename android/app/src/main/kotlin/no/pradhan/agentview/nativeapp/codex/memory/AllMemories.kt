package no.pradhan.agentview.nativeapp.codex.memory

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.plural
import no.pradhan.agentview.nativeapp.codex.profileLabel
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.sessions.matchesWords
import no.pradhan.agentview.nativeapp.sessions.queryWords
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.Loaded
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.codex.Row as Fact

private const val EXAMPLE = "Tell every new session something once, such as: the shop is closed on Sundays."

// The list: what waits for you, what every session is told and the folders. A search looks through these and through
// what was forgotten.
@Composable
internal fun ColumnScope.AllMemories(
    v: MemoryView,
    folders: Loaded<List<MemoryFolder>>,
    load: () -> Unit,
    listed: LazyListState,
    onBack: () -> Unit
) {
    val page = v.page
    val finding = page.query != null
    BackHandler(finding) { page.query = null }
    ListHead(v, onBack)
    if (!v.st.loaded) return Loading("Loading memories…")
    val first = v.st.reached && !everRemembered(v.st.facts) && folders.data.orEmpty().isEmpty()
    if (first && !finding) FirstMemory(v) else MemoryRows(v, folders, load, listed, Modifier.weight(1f))
}

private class Found(v: MemoryView, folders: List<MemoryFolder>, query: String) {
    val groups = memoryGroups(v.facts, folders, query)
    private val words = queryWords(query)
    val asks = v.asks.filter { words.isEmpty() || matchesWords(words, askTitle(it), null) }
    val twins = twins(groups.yours)
    val none = asks.isEmpty() && listOf(groups.yours, groups.projects, groups.retired).all { it.isEmpty() }
}

@Composable
private fun MemoryRows(
    v: MemoryView,
    folders: Loaded<List<MemoryFolder>>,
    load: () -> Unit,
    listed: LazyListState,
    modifier: Modifier = Modifier
) {
    val page = v.page
    val finding = page.query != null
    val found = remember(v.asks, v.facts, folders.data, page.query) {
        Found(v, folders.data.orEmpty(), page.query.orEmpty())
    }
    LazyColumn(modifier, listed) {
        if (!finding) item(key = "title") { LargeTitle("Memory") }
        item(key = "stale") { NotSynced(v, Modifier.padding(horizontal = Tokens.listPad)) }
        if (found.asks.isNotEmpty()) item(key = "waits") { GroupName("Waits for you", first = true) }
        items(found.asks, key = { it.id }) { a ->
            ItemRow(askTitle(a), { page.open(MemoryPlace.Ask, listOf(a.id)) }, RowLead.None)
        }
        memories("Every session is told", found.groups.yours, found.twins, page)
        folderRows(found.groups.projects, page)
        if (folders.data == null) item(key = "folders") { NoFolders(folders, load) }
        if (finding) memories("Forgotten", found.groups.retired, emptySet(), page)
        if (finding && found.none) item(key = "none") { EmptyState("No memories with those words") }
        item(key = "end") { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
    }
}

@Composable
private fun ListHead(v: MemoryView, onBack: () -> Unit) = Column {
    val page = v.page
    val query = page.query
    WhereHeader(null, if (query == null) "" else "Memory", if (query == null) onBack else ({ page.query = null })) {
        if (query == null) RoundAction("search", "Search", { page.query = "" })
        if (!v.hub.readOnly) RoundAction("plus", "Remember something", { page.open(MemoryPlace.New) })
    }
    if (query != null) SearchField(query, { page.query = it }, "Search in all memories", focus = true)
}

internal fun askTitle(a: MemoryAsk): String = when (a) {
    is MemoryAsk.Suggested -> a.fact.str("text").orEmpty()
    is MemoryAsk.Old -> a.fact.str("text").orEmpty()
    is MemoryAsk.Disagree -> "${a.new.str("text").orEmpty()} / ${a.old.str("text").orEmpty()}"
}

@Composable
private fun FirstMemory(v: MemoryView) = EmptyState(
    "Nothing to remember yet",
    hint = EXAMPLE,
    small = false,
    action = if (v.hub.readOnly) {
        null
    } else {
        { Button("Remember something", { v.page.open(MemoryPlace.New) }, variant = ButtonVariant.Filled) }
    }
)

private fun LazyListScope.memories(name: String, rows: List<Fact>, twins: Set<String>, page: MemoryPageState) {
    if (rows.isEmpty()) return
    item(key = "group-$name") { GroupName(name, first = false) }
    items(rows, key = { it.key }) { f ->
        // Work and personal ones with the same words look alike without it.
        val side = profileLabel(f.profile).takeIf { f.key in twins }
        val pin: @Composable () -> Unit = { TileworkIcon("pinned", "On top", Tokens.iconMd, tint = palette.fgMuted) }
        ItemRow(
            f.str("text").orEmpty(),
            { page.visit(f.key) },
            RowLead.None,
            time = side,
            trailing = pin.takeIf { isPinned(f) }
        )
    }
}

private fun LazyListScope.folderRows(all: List<MemoryFolder>, page: MemoryPageState) {
    if (all.isEmpty()) return
    val twice = all.groupingBy { folderName(it.path) }.eachCount()
    item(key = "group-folders") { GroupName("Folders", first = false) }
    items(all, key = { it.path }) {
        val name = folderName(it.path)
        val parent = folderName(it.path.substringBeforeLast('/')).takeIf { twice.getValue(name) > 1 }
        ItemRow(name, { page.folder = it.path }, RowLead.None, time = parent ?: plural(it.files.size, "file"))
    }
}

@Composable
private fun NoFolders(folders: Loaded<List<MemoryFolder>>, load: () -> Unit) {
    if (folders.error.isEmpty()) return EmptyState("Loading the folders…")
    NotLoaded("Could not load the folders", small = true, raw = folders.error, onRetry = load)
}
