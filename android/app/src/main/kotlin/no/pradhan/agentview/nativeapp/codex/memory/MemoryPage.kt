package no.pradhan.agentview.nativeapp.codex.memory

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.MenuEntries
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.away.rememberMacAway
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.pageText
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.tasks.matchesProfile
import no.pradhan.agentview.nativeapp.codex.wiki.proposalProfile
import no.pradhan.agentview.nativeapp.net.Drafts
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.rememberLoad

// All is the list. Ask is one of the questions that wait in it, and One a memory of it on its own page. Words, Edit,
// Again and New are the field: other words for a suggestion or a memory, one in place of two, and a new one.
internal enum class MemoryPlace { All, Ask, One, Words, Edit, Again, New }

// What was answered just now, which stands in the place of the question.
internal class MemorySaid(val title: String, val text: String, val undo: () -> Unit)

// What the page shows and what is typed on it. `drafts` keeps the words when the app is ended.
internal class MemoryPageState(private val drafts: Drafts) {
    var place by mutableStateOf(MemoryPlace.All)
        private set

    // The question, or the memories the page or its field is about, by their keys.
    var about by mutableStateOf(emptyList<String>())
        private set
    var folder by mutableStateOf<String?>(null)

    // What the search looks for, null while it is shut.
    var query by mutableStateOf<String?>(null)

    var said by mutableStateOf<MemorySaid?>(null)

    // Where a new memory goes: a folder, and else the sessions of one side.
    var into by mutableStateOf<String?>(null)
    var side by mutableStateOf<String?>(null)

    // What is typed for each field, until it is saved.
    private var typed by mutableStateOf(emptyMap<String, String>())

    // An emptied field stays empty while the app runs; the drafts hold only text.
    val words get() = typed[field] ?: drafts.get(draft).ifEmpty { null }

    // A link opened the memory, so Back leaves the page.
    var linked by mutableStateOf(false)
        private set

    val field get() = if (about.isEmpty()) NEW_FIELD else (listOf(place.name) + about).joinToString(" ")

    private val draft get() = "memory:$field"

    fun open(to: MemoryPlace, about: List<String> = emptyList(), link: Boolean = false) {
        this.about = about
        place = to
        linked = link
        said = null
    }

    fun list() = open(MemoryPlace.All)

    // The page of one memory, over the list as it is.
    fun visit(key: String, link: Boolean = false) = open(MemoryPlace.One, listOf(key), link)

    fun edit(key: String) = open(MemoryPlace.Edit, listOf(key), linked)

    fun type(text: String) {
        typed = typed + (field to text)
        drafts.set(draft, text)
    }

    fun drop() {
        typed = typed - field
        drafts.set(draft, "")
    }

    // One page back; what was typed is given up.
    fun leave() {
        val key = about.firstOrNull()
        if (place !in setOf(MemoryPlace.All, MemoryPlace.Ask, MemoryPlace.One)) drop()
        if (place == MemoryPlace.Edit && key != null) visit(key, linked) else list()
    }

    fun saved(): List<String> = listOf(
        place.name, about.joinToString(" "), folder.orEmpty(), query ?: SHUT, into.orEmpty(), side.orEmpty(), "$linked"
    ) + typed.flatMap { (k, v) -> listOf(k, v) }

    fun restored(s: List<String>) = apply {
        val next = s.iterator()::next
        place = MemoryPlace.valueOf(next())
        about = next().split(' ').filter { it.isNotEmpty() }
        folder = next().ifEmpty { null }
        query = next().takeIf { it != SHUT }
        into = next().ifEmpty { null }
        side = next().ifEmpty { null }
        linked = next().toBoolean()
        typed = s.drop(SAVED).chunked(2).associate { (k, v) -> k to v }
    }

    private companion object {
        const val NEW_FIELD = "new"
        const val SHUT = "\u0000"
        const val SAVED = 7
    }
}

// What the pages are about, and what the buttons do.
internal class MemoryView(
    val hub: Hub,
    val st: CodexState,
    val facts: List<Row>,
    val asks: List<MemoryAsk>,
    val now: Long,
    val page: MemoryPageState,
    val ops: MemoryOps
) {
    val answers get() = st.reached && !hub.readOnly

    // The question on the page.
    val ask = asks.firstOrNull { it.id == page.about.firstOrNull() }

    // Where a new memory goes: to the side that was picked, else to the one the app shows.
    val profile = page.side ?: proposalProfile(null, hub.codexFilter.value)

    fun find(key: String) = st.facts.firstOrNull { it.key == key && !it.deleted }
}

@Composable
private fun rememberView(hub: Hub, page: MemoryPageState): MemoryView {
    val filter by hub.codexFilter.collectAsStateWithLifecycle()
    val st by hub.codex.state.collectAsStateWithLifecycle()
    val facts = remember(st.facts, filter) {
        st.facts.filter { matchesProfile(filter.takeIf { it != "all" }, it) }
    }
    // The page has no clock: times are those of the last change.
    val now = remember(facts) { System.currentTimeMillis() }
    // A link opens its question also when the filter hides it.
    val linked = page.place == MemoryPlace.Ask && page.linked
    val asks = remember(st.facts, facts, linked, now) { memoryAsks(if (linked) st.facts else facts, now) }
    val ops = remember(hub) { MemoryOps(hub.codex, { text, undo -> hub.notify(text, undo) }) }
    return MemoryView(hub, st, facts, asks, now, page, ops)
}

// What waits for you, what every session is told and the folders with their own rules, as one list. A row opens a page.
@Composable
fun MemoryScreen(hub: Hub, asked: String, onBack: () -> Unit, modifier: Modifier = Modifier) {
    val (folders, load) = rememberLoad { hub.memoryFolders() }
    val page = rememberSaveable(
        saver = listSaver({ it.saved() }, { MemoryPageState(hub.drafts).restored(it) })
    ) { MemoryPageState(hub.drafts) }
    AskedMemory(hub, asked, page)
    TellPage {
        val open = hub.codex.state.value.facts.firstOrNull { it.key == page.about.singleOrNull() }
        pageText("Memory", if (open != null) "a memory" else page.folder?.substringAfterLast('/')) {
            fact("Open folder", page.folder)
            fact("Open memory", open?.let { "${it.text} (id ${it.id}, ${it.profile})" })
            fact("Search", page.query.orEmpty())
        }
    }
    // Read again once the Mac is out of reach, as the page then says itself how old it is.
    val offline = rememberMacAway(hub)
    WhileStarted(hub, offline) { hub.codex.sync() }
    val folder = page.folder
    if (folder != null) return FolderPage(hub, folder, load) { page.folder = null }
    val view = rememberView(hub, page)
    val listed = rememberLazyListState()
    val back = { if (page.linked && page.place != MemoryPlace.Edit) onBack() else page.leave() }
    BackHandler(page.place != MemoryPlace.All, back)
    Column(modifier.fillMaxSize()) {
        when (page.place) {
            MemoryPlace.All -> AllMemories(view, folders, load, listed, onBack)
            MemoryPlace.Ask -> AskPage(view, back)
            MemoryPlace.One -> OnePage(view, back)
            else -> WordsPage(view, folders.data.orEmpty(), load)
        }
    }
}

// Opens the memory a link asked for: the question about it while it waits for your OK, else its own page. One that is
// not here leaves the list.
@Composable
private fun AskedMemory(hub: Hub, asked: String, page: MemoryPageState) {
    var taken by rememberSaveable { mutableStateOf(asked.isEmpty()) }
    val st by hub.codex.state.collectAsStateWithLifecycle()
    LaunchedEffect(asked, st.loaded) {
        if (taken || !st.loaded) return@LaunchedEffect
        val groups = memoryGroups(st.facts, emptyList(), "")
        groups.waiting.firstOrNull { it.id == asked }?.let {
            page.open(MemoryPlace.Ask, listOf(MemoryAsk.Suggested(it, null).id), link = true)
        }
        (groups.yours + groups.retired).firstOrNull { it.id == asked }?.let {
            page.visit(it.key, link = true)
        }
        taken = true
    }
}

@Composable
private fun FolderPage(hub: Hub, folder: String, onChange: () -> Unit, onClose: () -> Unit) =
    FolderMemory(hub, folder, onChange = onChange) { shown ->
        val back = shown.onBack ?: onClose
        BackHandler(onBack = back)
        Column(Modifier.fillMaxSize()) {
            WhereHeader("lightbulb", "Memory", back) {
                if (shown.menu.isNotEmpty()) RoundMore { MenuEntries(shown.menu, it) }
            }
            Column(Modifier.weight(1f).verticalScroll(shown.scroll)) {
                LargeTitle(shown.title ?: folderName(folder))
                shown.body(this)
                Spacer(Modifier.padding(bottom = Tokens.sp16))
            }
            shown.foot?.let { foot -> BottomButtons(hub) { foot() } }
        }
    }
