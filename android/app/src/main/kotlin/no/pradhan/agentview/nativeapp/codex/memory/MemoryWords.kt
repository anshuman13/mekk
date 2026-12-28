package no.pradhan.agentview.nativeapp.codex.memory

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuEntries
import io.github.anshuman13.tilework.MenuEntry
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.codex.PERSONAL
import no.pradhan.agentview.nativeapp.codex.WORK
import no.pradhan.agentview.nativeapp.codex.profileLabel
import no.pradhan.agentview.nativeapp.codex.wiki.Change
import no.pradhan.agentview.nativeapp.codex.wiki.neverStore
import no.pradhan.agentview.nativeapp.codex.wiki.replacedClaim
import no.pradhan.agentview.nativeapp.codex.wiki.restatedClaim
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.WhereHeader

private const val EXAMPLE = "Such as: the shop is closed on Sundays"
private const val FIELD_LINES = 4

// The field for a memory's words. What is typed stays until it is saved, also while the Mac does not answer.
internal class Words(private val v: MemoryView, private val state: WordsState) {
    private val about = v.page.about.mapNotNull(v::find)
        .filter { it.str("state") in listOf(null, "live", "proposed") }
    private val gone = about.size < v.page.about.size

    // The field starts with what the memory says now.
    val text = v.page.words ?: about.firstOrNull()?.str("text").orEmpty()
    private val said = text.trim().split(Regex("\\s+")).joinToString(" ")
    private val same = v.page.place == MemoryPlace.Edit && said == about.firstOrNull()?.str("text")
    val blank get() = said.isEmpty()
    val away get() = state.away
    val why get() = state.why

    // The memory that a new one takes the place of.
    val restated = if (v.page.about.isEmpty() && v.page.into == null) {
        restatedClaim(
            said,
            v.st.facts,
            v.profile
        )
    } else {
        null
    }
    val waits = about.singleOrNull()?.takeIf { it.str("state") == "proposed" }

    fun type(to: String) {
        v.page.type(to)
        // It was about the words before.
        state.why = null
    }

    private fun changes(now: Long): List<Change> = when {
        gone -> emptyList()
        about.size == 2 -> written(said, about[0].profile, about, now)
        waits != null -> approvedAs(waits, said, v.st.facts, now)
        about.isNotEmpty() -> listOf(corrected(about[0], said, now))
        else -> written(said, v.profile, listOfNotNull(restated), now)
    }

    // `answers`: the Mac answered just now.
    fun save(answers: Boolean) {
        if (blank) return
        val changes = changes(System.currentTimeMillis())
        state.why = neverStore(said)?.let { "Not saved. It contains $it." }
            ?: "Not saved. This memory is gone. Your words stay here.".takeIf { changes.isEmpty() }
        state.away = state.why == null && !answers
        if (state.why != null || state.away) return
        // Saved as they were, there is nothing to take back.
        if (same) v.hub.notify("Saved")
        if (same || v.ops.run(changes, TOLD_ALL)) done()
    }

    fun done() {
        v.page.drop()
        v.page.list()
    }

    // One folder only: the words are a rule in its own file.
    suspend fun saveRule(folder: String, load: () -> Unit) {
        state.why = neverStore(said)?.let { "Not saved. It contains $it." }
        if (blank || state.why != null) return
        FolderState(v.hub, folder, { v.hub.undoable.tryEmit(it) }, load).addRule(said, null) { done() }
    }
}

// Why the words were not saved.
internal class WordsState {
    var away by mutableStateOf(false)
    var why by mutableStateOf<String?>(null)
}

@Composable
internal fun rememberWords(v: MemoryView): Words {
    val state = remember(v.page.field) { WordsState() }
    return Words(v, state)
}

@Composable
internal fun ColumnScope.WordsPage(v: MemoryView, folders: List<MemoryFolder>, load: () -> Unit) {
    val words = rememberWords(v)
    val new = v.page.place == MemoryPlace.New
    WhereHeader("lightbulb", "Memory", v.page::leave)
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        LargeTitle(
            when (v.page.place) {
                MemoryPlace.New -> "Remember this"
                MemoryPlace.Again -> "Write it again"
                else -> "Change the words"
            }
        )
        if (new) GoesTo(v, folders)
        Column(Modifier.padding(horizontal = Tokens.listPad).padding(top = Tokens.sp4, bottom = Tokens.sp16)) {
            WordsField(words)
            WordsAbout(v, words)
        }
    }
    WordsButton(v, words, load)
}

// Whether a new memory is for all folders or one, and for work or personal.
@Composable
private fun GoesTo(v: MemoryView, folders: List<MemoryFolder>) = Row(
    Modifier.padding(horizontal = Tokens.listPad),
    Arrangement.spacedBy(Tokens.sp4)
) {
    val page = v.page
    val all = MenuEntry("All folders", "") { page.into = null }
    val into = page.into
    Picks(
        into?.let(::folderName) ?: "All folders",
        listOf(all) + folders.map { f ->
            MenuEntry(folderName(f.path), "") { page.into = f.path }
        }
    )
    if (into == null) {
        Picks(
            profileLabel(v.profile),
            listOf(WORK, PERSONAL).map { p -> MenuEntry(profileLabel(p), "") { page.side = p } }
        )
    }
}

@Composable
private fun Picks(label: String, entries: List<MenuEntry>) = Box {
    var open by remember { mutableStateOf(false) }
    Button(label, { open = true }, variant = ButtonVariant.Raised, size = ButtonSize.Sm, opens = true)
    Menu(open, { open = false }, round = true) { MenuEntries(entries, { open = false }) }
}

// What the words are about: where they came from and what they take the place of.
@Composable
private fun WordsAbout(v: MemoryView, words: Words) {
    val about = v.page.about.mapNotNull(v::find)
    val one = about.singleOrNull()
    if (one != null) {
        val from = memoryFrom(one, v.now)
        About(from.head, from.words)
    }
    val old = if (one != null) listOfNotNull(replacedClaim(one, v.st.facts).takeIf { words.waits != null }) else about
    if (old.isEmpty()) return
    About(if (old.size == 2) "In place of both" else "In place of", old.joinToString("\n") { it.str("text").orEmpty() })
}

@Composable
private fun WordsField(words: Words) {
    val asks = remember { FocusRequester() }
    LaunchedEffect(Unit) { asks.requestFocus() }
    TextField(
        words.text,
        words::type,
        Modifier.focusRequester(asks).padding(bottom = Tokens.sp10),
        placeholder = EXAMPLE,
        minLines = FIELD_LINES
    )
    words.restated?.let { About("In place of", it.str("text")) }
}

// Save, and over it why the words are not saved yet.
@Composable
private fun WordsButton(v: MemoryView, words: Words, load: () -> Unit) {
    val scope = rememberCoroutineScope()
    var asks by remember { mutableStateOf(false) }
    val latest by rememberUpdatedState(words)
    // The Mac is asked first, as the page would say that chats know the words before it has them.
    val save = { retry: Boolean ->
        asks = true
        val folder = v.page.into.takeIf { v.page.place == MemoryPlace.New }
        scope.launch {
            val store = v.hub.codex
            if (folder != null) {
                latest.saveRule(folder, load)
            } else {
                latest.save((retry || store.state.value.reached) && store.answers())
            }
            asks = false
        }
        Unit
    }
    BottomButtons(v.hub) {
        val why = words.why ?: "Not saved. Your words stay here.".takeIf { words.away }
        why?.let { NotSaved(it) }
        if (words.away) {
            Button("Retry", { save(true) }, variant = ButtonVariant.Filled, enabled = !asks, fill = true)
        } else {
            val on = !words.blank && !asks
            Button("Save", { save(false) }, variant = ButtonVariant.Filled, enabled = on, fill = true)
        }
    }
}

@Composable
private fun NotSaved(text: String) = Text(
    text,
    Modifier.fillMaxWidth().background(palette.sunken, RoundedCornerShape(Tokens.radiusLg))
        .padding(horizontal = Tokens.sp8, vertical = Tokens.sp6),
    style = Type.body,
    color = palette.fg
)
