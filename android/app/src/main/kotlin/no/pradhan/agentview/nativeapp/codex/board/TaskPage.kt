package no.pradhan.agentview.nativeapp.codex.board

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableIntState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HeaderFade
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.CARD_ROUTE
import no.pradhan.agentview.nativeapp.app.NEW_CARD
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.rowLink
import no.pradhan.agentview.nativeapp.codex.ChangedElsewhere
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.HeldField
import no.pradhan.agentview.nativeapp.codex.rememberHeld
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.codex.Row as ItemRow

// How long typed text waits for the next key before it is saved.
internal const val SAVE_AFTER_MS = 700L

// What a sketch from the list does: it goes under the caret, or takes the place of another.
internal class Linking(val instead: SketchKey? = null)

// The description of a task with what is open over it. card is null for a new one.
internal class TaskWork(
    val hub: Hub,
    val api: BoardApi,
    val text: TaskText,
    val sketches: TaskSketches,
    val card: String?,
    uploads: MutableIntState = mutableIntStateOf(0),
    private val keep: () -> Unit
) {
    val readOnly = hub.readOnly
    var linking by mutableStateOf<Linking?>(null)
    var larger by mutableStateOf<SketchKey?>(null)
    var adding by uploads
    val first = FirstSketch()

    // The page was closed while the server had something to answer.
    var left = false

    fun link(l: LinkableSketch) {
        val instead = linking?.instead
        linking = null
        larger = null
        sketches.link(l)
        val line = sketchLine(l.name, l.slug, l.screen)
        if (instead == null) text.insert(line) else text.swap(instead, line)
        keep()
    }

    fun add(line: String) {
        text.insert(line)
        keep()
    }

    fun save() = keep()

    fun remove(link: Int) {
        larger = null
        text.remove(link)
        keep()
    }
}

// Where a task leads. onOpen opens the one that Draw one made in its place, onSubtask one over it, and onDone closes it
// to the Board or to the task it is under.
class CardLinks(
    val onBack: () -> Unit,
    val onOpen: (ItemRow) -> Unit,
    val onSubtask: (ItemRow) -> Unit,
    val onDone: (parent: ItemRow?) -> Unit
)

// A task of the Board, or the one that is being written, on a page of its own.
@Composable
internal fun CardScreen(
    hub: Hub,
    st: CodexState,
    route: String,
    to: CardLinks
) {
    val api = remember(hub) { BoardApi(hub.api) }
    val act = remember(hub) { BoardActions(hub.codex, hub::notify) }
    val rows = hub.board.rows(st.items)
    if (route == NEW_CARD) return NewTaskPage(hub, api, act, rows.projects, to.onBack, to.onOpen)
    val key = route.removePrefix(CARD_ROUTE)
    val card = rows.all.firstOrNull { it.key == key }
    if (card != null) return TaskPage(hub, api, act, card, rows, to)
    Column(Modifier.fillMaxSize()) {
        ItemHeader(to.onBack)
        EmptyState("This task is gone", small = false)
    }
}

@Composable
private fun SaveWhileTyping(field: HeldField) = LaunchedEffect(field) {
    snapshotFlow { field.typed }.drop(1).collectLatest {
        delay(SAVE_AFTER_MS)
        field.save()
    }
}

@Composable
private fun SeenOnce(hub: Hub, act: BoardActions, card: ItemRow) =
    LaunchedEffect(card.key) { if (!hub.readOnly) act.seen(card) }

// Done closes the page; any other status leaves it open.
private fun BoardActions.close(card: ItemRow, to: Column, onDone: () -> Unit) {
    if (move(card, to) && to == Column.Done) onDone()
}

@Composable
private fun TaskPage(
    hub: Hub,
    api: BoardApi,
    act: BoardActions,
    card: ItemRow,
    rows: BoardRows,
    to: CardLinks
) {
    SeenOnce(hub, act, card)
    val title = rememberHeld(hub, card, "title")
    val text = rememberHeld(hub, card, "text")
    SaveWhileTyping(title)
    SaveWhileTyping(text)
    val latest by rememberUpdatedState(card)
    val project by rememberUpdatedState(rows.projectOf(card))
    val work = remember(card.key) {
        val sketches = TaskSketches(api, { hub.codex.current(latest) }, { project })
        TaskWork(hub, api, TaskText({ text.typed }, text::type), sketches, card.id) {
            title.save()
            text.save()
        }
    }
    DisposableEffect(work) { onDispose { work.left = true } }
    LaunchedEffect(work) {
        val asked = hub.board.takeDraw(card.id) ?: return@LaunchedEffect
        work.first.text = asked
        work.drawFirst()
    }
    val parent = rows.parentOf(card)
    val scroll = rememberScrollState()
    val (head, body) = remember { FocusRequester() to FocusRequester() }
    TaskOver(work, work::drawFirst) {
        ItemHeader(to.onBack, scroll::value, { SmallTitle(card.shownTitle) }) {
            TaskMore(work, card, { head.requestFocus() }) {
                act.remove(card)
                to.onBack()
            }
        }
        Box(Modifier.weight(1f)) {
            Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(bottom = Tokens.sp20)) {
                val pad = Modifier.padding(horizontal = Tokens.headPad)
                Column(pad) {
                    TitleField(title.typed, title::type, hub.readOnly, { body.requestFocus() }, head)
                    ChangedElsewhere(title)
                }
                val onMove = { column: Column -> act.close(card, column) { to.onDone(parent) } }
                val onProject = { to: String? -> act.toProject(card, to) }
                TaskProps(
                    Choice(card.column, onMove.takeUnless { hub.readOnly }),
                    // A subtask goes with the project of its task.
                    Choice(project, onProject.takeUnless { hub.readOnly }).takeIf { parent == null },
                    rows.projects,
                    Modifier.padding(top = Tokens.sp2)
                )
                Column(pad) {
                    TaskBody(work, body)
                    ChangedElsewhere(text)
                }
                if (parent == null) Subtasks(hub, card, rows, act, to.onSubtask)
                Resources(work)
            }
            HeaderFade(fadeShown(scroll::value))
        }
    }
}

@Composable
private fun TaskMore(work: TaskWork, card: ItemRow, onEdit: () -> Unit, onDelete: () -> Unit) {
    val copy = rememberCopyText()
    val images = rememberTaskImages(work)
    var copying by remember { mutableStateOf(false) }
    RoundMore { close ->
        DisposableEffect(Unit) { onDispose { copying = false } }
        val line = @Composable { text: String, icon: String, act: () -> Unit ->
            MenuItem(text, icon, {
                close()
                act()
            })
        }
        if (copying) {
            line("Copy link", "chain") { copy(rowLink("card", card.key), "Link") }
            line("Copy title", "copy") { copy(card.shownTitle, "Title") }
            card.text?.ifBlank { null }?.let { text -> line("Copy description", "copy") { copy(text, "Description") } }
            return@RoundMore
        }
        MenuItem("Copy", "copy", { copying = true }, opens = true)
        if (work.readOnly) return@RoundMore
        MenuSeparator()
        line("Edit task", "pen", onEdit)
        line("Link a sketch", "chain") { work.linking = Linking() }
        line("Draw a sketch", "sketch", work.first::show)
        line("Add image", "picture", images.choosePhoto)
        MenuSeparator()
        DeleteItem("Delete task", close, onDelete)
    }
}

@Composable
internal fun DeleteItem(text: String, close: () -> Unit, onDelete: () -> Unit) = MenuItem(text, "bin", {
    close()
    onDelete()
}, danger = true)

// Reads a sketch again when the server says that its next version began, ended or failed, and all of them when the
// connection is back, since what was said meanwhile is lost.
@Composable
private fun HearDrawings(work: TaskWork) {
    LaunchedEffect(work) {
        work.hub.sketchDrawn.collect { m ->
            val key = SketchKey(m.slug, m.screen)
            if (m.card == work.card && key in work.text.sketches) launch { work.sketches.read(key) }
        }
    }
    LaunchedEffect(work) {
        work.hub.connected.drop(1).filter { it }.collect { work.text.sketches.forEach { work.sketches.read(it) } }
    }
}

// The page with what opens over it: one sketch at its full size, the list a sketch is linked from, or the line for a
// new one, which onDraw has drawn.
@Composable
internal fun TaskOver(work: TaskWork, onDraw: () -> Unit, page: @Composable ColumnScope.() -> Unit) {
    HearDrawings(work)
    work.text.sketches.forEach { key ->
        val tries = work.sketches[key].tries
        WhileStarted(work, key, tries) { work.sketches.follow(key) }
    }
    if (work.text.asksScreens) {
        LaunchedEffect(work) {
            work.sketches.designs().onSuccess { all ->
                work.text.screens = all.map { DrawnScreen(it.slug, it.screen, it.name) }
            }
        }
    }
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize(), content = page)
        // It may have been taken out of the text on another device.
        val larger = work.larger?.takeIf { it in work.text.sketches }
        if (larger != null) {
            BackHandler { work.larger = null }
            LargerSketch(work, larger)
        }
    }
    if (work.linking != null) LinkSheet(work) { work.linking = null }
    if (work.first.open) DrawSheet(work.first, onDraw)
}
