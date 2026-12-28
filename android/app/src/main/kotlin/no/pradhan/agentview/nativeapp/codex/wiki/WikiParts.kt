package no.pradhan.agentview.nativeapp.codex.wiki

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuEntries
import io.github.anshuman13.tilework.MenuEntry
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import io.github.anshuman13.tilework.stateLine
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.meetings.safeHref
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RowLead

// What the pages of the Library have in common: a row that opens a menu, and what can be done to one fact.

// A row whose press opens a menu under it.
@Composable
internal fun MenuRow(
    title: CharSequence,
    entries: List<MenuEntry>,
    line: CharSequence? = null,
    time: String? = null,
    selected: Boolean = false
) = Box {
    var open by remember { mutableStateOf(false) }
    ItemRow(title, { open = true }, RowLead.None, line = line, wraps = true, time = time, selected = selected)
    Box(Modifier.align(Alignment.BottomEnd)) {
        Menu(open, { open = false }, round = true) { MenuEntries(entries, { open = false }) }
    }
}

// Where a fact was said, as something to open: a link, or the session of a chat.
internal fun waysOf(f: Row, open: (String) -> Unit, chat: (String) -> Unit): List<MenuEntry> {
    val ways = sourcesOf(f).mapNotNull { s -> safeHref(s.url)?.let { href -> s.label to { open(href) } } } +
        listOfNotNull(chatOf(f)?.let { id -> "its session" to { chat(id) } })
    return ways.map { (label, go) ->
        MenuEntry(if (ways.size == 1) "Open where it was said" else "Open $label", "link-external", onClick = go)
    }
}

// "Christmas sales, 21 Dec".
internal fun saidLine(f: Row, now: Long): String {
    val from = sourcesOf(f).map { it.label }.filter { it.isNotBlank() }
        .ifEmpty { listOfNotNull(proposalSource(f.id, f.str("added_by"))?.label) }
    return (from + listOfNotNull(f.long("at")?.takeIf { it > 0 }?.let { shortDate(it, now) })).joinToString(", ")
}

// What the menu of one fact does.
internal class FactDoes(
    val actions: TaskActions,
    val readOnly: Boolean,
    val chat: (String) -> Unit,
    val edit: (Row) -> Unit
)

@Composable
internal fun factEntries(f: Row, page: String, now: Long, does: FactDoes): List<MenuEntry> {
    val copyText = rememberCopyText()
    val uri = LocalUriHandler.current
    val copy = MenuEntry("Copy with its source", "copy") { copyText(citeText(page, f, now), "Fact") }
    val edit = MenuEntry("Edit", "edit") { does.edit(f) }
    val said = waysOf(f, uri::openUri, does.chat)
    return (if (does.readOnly) emptyList() else listOf(edit) + answers(f, does.actions)) + copy + said
}

// Whether a fact is still true, by its state.
private fun answers(f: Row, actions: TaskActions): List<MenuEntry> {
    if (f.str("state") == "retired") {
        return listOf(
            MenuEntry("True again", "history") { actions.change(f, mapOf("state" to null), "It is true again") }
        )
    }
    val still = MenuEntry("Still true", "check") {
        actions.change(f, mapOf("at" to System.currentTimeMillis()), "Checked today")
    }
    val gone = MenuEntry("Not true any more", "archive") {
        actions.change(f, mapOf("state" to "retired"), "Moved under what was true before")
    }
    val settled = MenuEntry("Mark as settled", "check") {
        actions.change(f, mapOf("contested" to null), "Marked as settled")
    }
    return listOf(still, gone) + listOfNotNull(settled.takeIf { contestOf(f) != null })
}

// Who sees it differently, under a fact that is not settled.
@Composable
internal fun contestLine(f: Row): CharSequence? =
    contestOf(f)?.let {
        stateLine("Not settled", palette.warn, listOf(it.by, it.note).filter(String::isNotBlank).joinToString(": "))
    }
