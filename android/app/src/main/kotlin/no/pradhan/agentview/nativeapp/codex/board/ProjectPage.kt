package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.InlineField
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.aboveSnacks
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.delay
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.openNew
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.Row as ItemRow

// What the project is for. It is saved after a pause in the typing and when the page closes, and follows another device
// while nothing is typed.
@Composable
private fun Summary(stored: String, readOnly: Boolean, onSave: (String) -> Unit) {
    var typed by remember { mutableStateOf(stored) }
    var seen by remember { mutableStateOf(stored) }
    val save by rememberUpdatedState { if (typed.trim() != seen.trim()) onSave(typed) }
    LaunchedEffect(stored) {
        if (typed == seen) typed = stored
        seen = stored
    }
    LaunchedEffect(typed) {
        delay(SAVE_AFTER_MS)
        save()
    }
    DisposableEffect(Unit) { onDispose { save() } }
    val place = Modifier.fillMaxWidth().padding(top = Tokens.sp2)
    if (readOnly) {
        if (stored.isNotEmpty()) Text(stored, place, style = Type.body, color = palette.fgMuted)
        return
    }
    InlineField(
        typed,
        { typed = it },
        "What it is for",
        place,
        placeholder = "What it is for",
        style = Type.body.copy(color = palette.fgMuted),
        keyboardOptions = KeyboardOptions(KeyboardCapitalization.Sentences)
    )
}

// The page of a project, or of the tasks without one, whose name is "": what it is for, its open tasks with the done
// ones folded under them, and Build, which writes the prompt in a new chat and leaves sending it to you.
@Composable
internal fun ProjectPage(hub: Hub, st: CodexState, name: String, to: ProjectLinks) {
    val act = remember(hub) { ProjectActions(hub.codex, hub::notify) }
    val cards = remember(hub) { BoardActions(hub.codex, hub::notify) }
    val rows = hub.board.rows(st.items)
    val project = rows.list.firstOrNull { it.name == name }
    if (project == null && name.isNotEmpty()) {
        Column(Modifier.fillMaxSize()) {
            PageHeader("Project", onBack = to.back)
            EmptyState("This project is gone", small = false)
        }
        return
    }
    var renaming by remember { mutableStateOf(false) }
    var moving by remember { mutableStateOf<String?>(null) }
    val (tasks, done) = rows.tasksOf(name) to rows.doneOf(name)
    val menu: @Composable (() -> Unit) -> Unit = { close ->
        MenuItem("Rename", "edit", {
            close()
            renaming = true
        })
        DeleteItem(close) {
            to.back()
            act.remove(name)
        }
    }
    Column(Modifier.fillMaxSize()) {
        ItemHeader(to.back, menu.takeUnless { hub.readOnly || project == null })
        val move = { card: ItemRow -> moving = card.key }
        val add = { to.add(name) }.takeUnless { hub.readOnly }
        ProjectTasks(tasks, done, move.takeUnless { hub.readOnly }, to.open, add, Modifier.weight(1f)) {
            Text(projectLabel(name), Modifier.semantics { heading() }, style = Type.title, color = palette.fgStrong)
            if (project != null) {
                Summary(rows.rowOf(project)?.text.orEmpty(), hub.readOnly) { act.summary(name, it) }
            }
        }
        if (project != null && !hub.readOnly && tasks.isNotEmpty()) {
            Box(
                Modifier.aboveSnacks(hub.shell.snackFloor)
                    .padding(start = Tokens.listPad, top = Tokens.sp4, end = Tokens.listPad, bottom = Tokens.sp8)
            ) {
                Button(
                    "Build",
                    { hub.openNew { buildText(name, tasks) } },
                    Modifier.fillMaxWidth(),
                    ButtonVariant.Filled,
                    ButtonSize.Lg
                )
            }
        }
    }
    if (renaming) RenameDialog(name, act, { renaming = false }, to.renamed)
    (tasks + done).firstOrNull { it.key == moving }?.let { card ->
        StatusSheet(card.column, { cards.move(card, it) }) { moving = null }
    }
}

// The done tasks are folded away each time the project opens, unless all are done.
@Composable
private fun ProjectTasks(
    tasks: List<ItemRow>,
    done: List<ItemRow>,
    onMove: ((ItemRow) -> Unit)?,
    onOpen: (ItemRow) -> Unit,
    onAdd: (() -> Unit)?,
    modifier: Modifier = Modifier,
    head: @Composable () -> Unit
) {
    var shows by rememberSaveable { mutableStateOf<Boolean?>(null) }
    val open = shows ?: tasks.isEmpty()
    val row = @Composable { card: ItemRow ->
        val column = card.column ?: Column.Unrefined
        BoardRow(card, column, null, onMove?.let { { it(card) } }, { onOpen(card) }, end = column.label, opens = true)
    }
    val none = tasks.isEmpty() && done.isEmpty()
    LazyColumn(modifier.fillMaxWidth(), contentPadding = PaddingValues(bottom = Tokens.sp12)) {
        item(key = "head") {
            Column(Modifier.padding(horizontal = Tokens.listPad).padding(bottom = Tokens.sp8)) {
                head()
                if (onAdd != null && !none) {
                    Button("New task", onAdd, Modifier.padding(top = Tokens.sp6), ButtonVariant.Outlined)
                }
            }
        }
        if (none) item(key = "none") { NoTasks(onAdd) }
        items(tasks, key = { it.key }) { row(it) }
        if (done.isEmpty()) return@LazyColumn
        item(key = "done") { DoneRow(open) { shows = !open } }
        if (open) items(done, key = { it.key }) { row(it) }
    }
}

@Composable
private fun NoTasks(onAdd: (() -> Unit)?) = EmptyState(
    "No tasks in this project",
    Modifier.padding(top = Tokens.sp24),
    hint = "A task here is something you want built.",
    icon = "project",
    action = onAdd?.let { add -> { Button("New task", add, variant = ButtonVariant.Filled) } }
)
