package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.codex.Row as ItemRow

// Finds a task of the Board by its words. They, the open rows and the scroll place are kept while a task is open over
// it, and the field has the keyboard only when the page opens.
@Composable
internal fun FindPage(rows: BoardRows, now: Long, onMove: ((ItemRow, Column) -> Unit)?, links: FindLinks) {
    var words by rememberSaveable { mutableStateOf("") }
    // Whether the done ones are open, once you pressed their row. They are when only they match.
    var done by rememberSaveable { mutableStateOf<Boolean?>(null) }
    var opened by rememberSaveable { mutableStateOf(false) }
    val focus = remember { !opened }
    LaunchedEffect(Unit) { opened = true }
    var moving by remember { mutableStateOf<String?>(null) }
    val list = rememberLazyListState()
    val found = remember(rows, words, dayOf(now)) { rows.find(words, now) }
    Column(Modifier.fillMaxSize()) {
        PageHeader("Find a task", onBack = links.back)
        SearchField(words, {
            words = it
            done = null
            list.requestScrollToItem(0)
        }, "Words from a task", focus = focus)
        when {
            words.isBlank() -> Unit
            found.none -> Nothing(words.trim(), links)
            else -> LazyColumn(Modifier.fillMaxSize(), list, contentPadding = PaddingValues(bottom = Tokens.sp16)) {
                val open = done ?: found.open.isEmpty()
                val row = @Composable { card: ItemRow ->
                    val move = { moving = card.key }
                    FoundRow(rows, card, move.takeIf { onMove != null }) { links.open(card) }
                }
                hits(found, open, { done = !open }, row)
            }
        }
    }
    rows.all.firstOrNull { it.key == moving }?.let { card ->
        StatusSheet(card.column, { onMove?.invoke(card, it) }) { moving = null }
    }
}

// The months change with the day at most.
private const val DAY_MS = 86_400_000L
private fun dayOf(now: Long) = now / DAY_MS

private fun LazyListScope.hits(
    found: FoundRows,
    open: Boolean,
    onToggle: () -> Unit,
    row: @Composable (ItemRow) -> Unit
) {
    items(found.open, key = { it.key }) { row(it) }
    if (found.done.isEmpty()) return
    item(key = "done") { DoneRow(open, onToggle) }
    if (!open) return
    found.done.forEach { (month, cards) ->
        item(key = "month:$month") { SectionHeader(month) }
        items(cards, key = { it.key }) { row(it) }
    }
}

@Composable
private fun FoundRow(rows: BoardRows, card: ItemRow, onMove: (() -> Unit)?, onOpen: () -> Unit) {
    val column = card.column ?: Column.Unrefined
    val under = placeOf(rows.projectOf(card), rows.parentOf(card)?.shownTitle).ifEmpty { null }
    // Done ones stand under their month.
    BoardRow(card, column, under, onMove, onOpen, end = column.label.takeIf { column != Column.Done }, opens = true)
}

@Composable
private fun Nothing(words: String, links: FindLinks) = EmptyState(
    "No task with those words",
    hint = if (links.make == null) null else "You can make it a new one.",
    icon = "search",
    small = false
) {
    Column(verticalArrangement = Arrangement.spacedBy(Tokens.sp4), horizontalAlignment = Alignment.CenterHorizontally) {
        links.make?.let { make -> Button("Make it a new task", { make(words) }, variant = ButtonVariant.Filled) }
        Button("Search everything", { links.everything(words) }, variant = ButtonVariant.Outlined)
    }
}
