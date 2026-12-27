package no.pradhan.agentview.nativeapp.codex.tasks

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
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
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.RowPick
import no.pradhan.agentview.nativeapp.codex.SelectionBar
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.TaskMenu
import no.pradhan.agentview.nativeapp.codex.TaskRowView
import no.pradhan.agentview.nativeapp.codex.chosenRows
import no.pradhan.agentview.nativeapp.codex.isLateRow
import no.pradhan.agentview.nativeapp.codex.neverSynced
import no.pradhan.agentview.nativeapp.codex.sheets.MoveSheet
import no.pradhan.agentview.nativeapp.codex.togglePick
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.RetryLoad
import no.pradhan.agentview.nativeapp.ui.SaidText
import no.pradhan.agentview.nativeapp.ui.WhereHeader

// The routes of the pages over the Tasks tab.
const val TASKS_ROUTE = "tasks:"

fun viewOf(route: String?): TaskView = TaskView.entries.firstOrNull { it.route == route } ?: TaskView.List

// The picked rows; keys is null while none are being picked.
internal class TaskPicks(val keys: Set<String>?, val set: (Set<String>?) -> Unit)

// Where the pages of Tasks lead.
internal class TaskLinks(
    val open: (Row) -> Unit,
    val back: () -> Unit,
    val reads: () -> Unit,
    val retry: () -> Unit
)

// The Tasks tab, or a page over it, which has a header of its own.
@Composable
internal fun TasksPage(
    st: CodexState,
    profile: String?,
    now: Long,
    actions: TaskActions,
    route: String?,
    picks: TaskPicks,
    links: TaskLinks
) = Column(Modifier.fillMaxSize()) {
    val view = viewOf(route)
    var more by rememberSaveable { mutableIntStateOf(0) }
    val page = remember(st.items, profile, view, more, now / MINUTE_MS) {
        taskPage(st.items, profile, view, now, more)
    }
    if (view != TaskView.List) WhereHeader("checklist", "Tasks", links.back)
    val list = TaskList(now, actions, picks, links.open)
    when {
        view != TaskView.List -> TaskRows(page, list, view) { more++ }
        page.blank && neverSynced(st) -> NotLoaded(links.retry)
        page.blank -> NoTasks(links.reads)
        else -> TaskRows(page, list, view) {}
    }
}

@Composable
private fun NoTasks(onReads: () -> Unit) = EmptyState(
    "No tasks yet",
    hint = "Write one in the field below, or let Mordin find them in your meetings, Slack and mail.",
    icon = "checklist",
    small = false
) { Button("Choose what Mordin reads", onReads) }

@Composable
private fun NotLoaded(onRetry: () -> Unit) = EmptyState(
    "Could not load the tasks",
    hint = "What you add is kept on this phone",
    small = false
) { RetryLoad(onRetry, variant = ButtonVariant.Filled) }

// What the dots of the Tasks tab have: the other pages, and what can be done with all late tasks at once.
@Composable
internal fun TasksMenu(
    st: CodexState,
    profile: String?,
    now: Long,
    actions: TaskActions,
    push: (String) -> Unit,
    close: () -> Unit
) {
    val icons = mapOf(TaskView.Week to "calendar", TaskView.Waiting to "person", TaskView.Finished to "pass")
    icons.forEach { (view, icon) ->
        MenuItem(view.title, icon, {
            close()
            view.route?.let(push)
        })
    }
    val late = remember(st.items, profile, now / MINUTE_MS) {
        taskPage(st.items, profile, TaskView.List, now).parts.firstOrNull { it.label == LATE }?.rows.orEmpty()
    }
    if (late.isEmpty()) return
    MenuSeparator()
    val all = { label: String, icon: String, answer: OldAnswer ->
        Triple(label, icon) {
            close()
            val failed = actions.answerOld(late, answer) { answerSaid(answer, it, now) }
            if (failed.isNotEmpty()) actions.say(notSaved(failed.map(::taskTitle)))
        }
    }
    listOf(
        all("Move all late to today", "clock", OldAnswer.Today),
        all("Move all late to tomorrow", "calendar", OldAnswer.Another(Shift.Tomorrow)),
        all("Drop all late", "close", OldAnswer.Drop)
    ).forEach { (label, icon, run) -> MenuItem(label, icon, run) }
}

// What the rows of a page need: the time, what a row does and which are picked.
internal class TaskList(
    val now: Long,
    val actions: TaskActions,
    val picks: TaskPicks,
    val open: (Row) -> Unit
) {
    // Only an open task is picked with the others.
    fun pick(r: Row): RowPick? {
        if (r.status != "open") return null
        val keys = picks.keys
        return RowPick(keys != null, keys?.contains(r.key) == true) { picks.set(togglePick(keys, r.key)) }
    }
}

private fun noneLine(view: TaskView) = when (view) {
    TaskView.List -> "Nothing is open."
    TaskView.Week -> "Nothing is due this week."
    TaskView.Waiting -> "You wait for nobody."
    TaskView.Finished -> "Nothing is finished yet."
}

@Composable
private fun TaskRows(page: TaskPageOf, list: TaskList, view: TaskView, onMore: () -> Unit) {
    val picks = list.picks
    val chosen = chosenRows(page.parts.flatMap { it.rows }.filter { it.status == "open" }, picks.keys)
    KeepPicks(chosen, picks)
    Box(Modifier.fillMaxSize()) {
        // The last rows clear the bar that is there while you pick.
        val under = if (picks.keys != null) Tokens.fab + Tokens.sp16 else Tokens.sp16
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = under)) {
            if (view != TaskView.List) item(key = "title") { LargeTitle(view.title) }
            if (page.parts.isEmpty()) item(key = "none") { SaidText(noneLine(view)) }
            page.parts.forEachIndexed { i, part -> taskPart(part, i == 0, list) }
            page.more?.let { item(key = "more") { MoreRow(it, onMore, start = Tokens.listPad) } }
        }
        if (picks.keys != null) PickBar(chosen, picks, list.now, list.actions)
    }
}

private fun LazyListScope.taskPart(part: TaskPart, first: Boolean, list: TaskList) {
    item(key = "part-${part.label}") { GroupName(part.label, first, inset = Tokens.listPad) }
    items(part.rows, key = { it.key }) { r ->
        TaskRowView(r, list.now, list.actions, part.end, list.pick(r)) { list.open(r) }
    }
}

// A picked row that has left the list is not picked any more.
@Composable
private fun KeepPicks(chosen: List<Row>, picks: TaskPicks) {
    val keys = picks.keys
    LaunchedEffect(chosen.size, keys?.size) {
        if (keys != null && chosen.size != keys.size) picks.set(chosen.map { it.key }.toSet())
    }
}

@Composable
private fun BoxScope.PickBar(
    chosen: List<Row>,
    picks: TaskPicks,
    now: Long,
    actions: TaskActions
) {
    var moving by remember { mutableStateOf(false) }
    if (moving) {
        MoveSheet(now, { at, said ->
            actions.reschedule(chosen, at, said)
            picks.set(null)
        }) { moving = false }
    }
    SelectionBar(
        chosen.size,
        { kind ->
            actions.bulk(chosen, kind)
            picks.set(null)
        },
        { moving = true },
        { picks.set(null) },
        Modifier.align(Alignment.BottomCenter),
        menu = chosen.singleOrNull()?.let { r ->
            {
                    close ->
                val leave = {
                    close()
                    picks.set(null)
                }
                TaskMenu(r, isLateRow(r, now), leave, actions)
            }
        }
    )
}
