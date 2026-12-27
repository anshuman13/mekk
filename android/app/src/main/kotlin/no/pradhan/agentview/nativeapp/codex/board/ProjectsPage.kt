package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextDialog
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.neverSynced
import no.pradhan.agentview.nativeapp.ui.ProjectMark
import no.pradhan.agentview.nativeapp.ui.RetryLoad
import no.pradhan.agentview.nativeapp.ui.Stage
import no.pradhan.agentview.nativeapp.codex.Row as ItemRow

private val ProgressState.stage get() = when (this) {
    ProgressState.Todo -> Stage.Waiting
    ProgressState.Going -> Stage.Half
    ProgressState.Done -> Stage.Done
}

@Composable
internal fun ProjectsHeader(items: List<ItemRow>, hub: Hub, sheets: BoardSheets, onMenu: () -> Unit) =
    PageHeader("Projects", onMenu = onMenu) {
        if (!hub.readOnly && hub.board.rows(items).list.isNotEmpty()) {
            IconBtn("add", "New project", { sheets.naming = true })
        }
    }

// A project with its mark and its status in words, here and on the Board.
@Composable
internal fun ProjectLine(project: Project, menu: ProjectMenu?, onOpen: () -> Unit) = ListRow(
    project.label,
    leading = { project.progress.let { ProjectMark(it.state.stage, percent = it.percent) } },
    trailing = { RowEnd(project.progress.state.label) },
    menu = menu?.let { m -> { close -> ProjectMenuItems(m, close) } },
    onClick = onOpen
)

// A project on the Projects page, with what it is for. A mark has a colour only when the project is done.
@Composable
private fun ProjectRowLine(project: Project, about: String?, headed: Boolean, menu: ProjectMenu?, onOpen: () -> Unit) {
    val progress = project.progress
    ListRow(
        project.label,
        meta = about,
        leading = {
            val tint = if (project.isDone) palette.ok else palette.fgMuted
            ProjectMark(progress.state.stage, percent = progress.percent, tint = tint)
        },
        trailing = {
            val end = if (headed) progress.count else progress.state.label
            Text(end, style = Type.subheadline, color = palette.fgMuted)
        },
        menu = menu?.let { m -> { close -> ProjectMenuItems(m, close) } },
        menuButton = false,
        clamp = 2,
        metaClamp = 1,
        onClick = onOpen
    )
}

// What a long press on a project offers. up and down are null at the ends of the list.
internal class ProjectMenu(
    val up: (() -> Unit)?,
    val down: (() -> Unit)?,
    val rename: () -> Unit,
    val delete: () -> Unit
)

@Composable
private fun ProjectMenuItems(m: ProjectMenu, close: () -> Unit) {
    val then = { act: () -> Unit ->
        {
            close()
            act()
        }
    }
    m.up?.let { MenuItem("Move up", "arrow-up", then(it)) }
    m.down?.let { MenuItem("Move down", "arrow-down", then(it)) }
    MenuItem("Rename", "edit", then(m.rename))
    DeleteItem(close, m.delete)
}

// The projects by status. menu gets a project and those with its status before and after it.
@Composable
private fun ProjectList(
    hub: Hub,
    st: CodexState,
    list: List<Project>,
    onOpen: (String) -> Unit,
    menu: (Project, Project?, Project?) -> ProjectMenu
) {
    val shown = remember(list) { ProjectGroups(list) }
    val abouts = remember(st.items) {
        projectRows(st.items).associate { it.id to it.text?.trim()?.lineSequence()?.first()?.ifEmpty { null } }
    }
    // The finished ones show once their heading is pressed, and when all are finished.
    var pressed by rememberSaveable { mutableStateOf<Boolean?>(null) }
    val finished = pressed ?: list.all { it.isDone }
    LazyColumn(Modifier.fillMaxSize(), hub.board.projects, contentPadding = PaddingValues(bottom = Tokens.sp16)) {
        shown.groups.forEach { (state, group) ->
            val folds = shown.headed && state == ProgressState.Done
            if (shown.headed) {
                item(key = "head:${state.key}") {
                    GroupHead(state, group.size, finished.takeIf { folds }) { pressed = !finished }
                }
            }
            if (!folds || finished) {
                itemsIndexed(group, key = { _, p -> "project:${p.name}" }) { i, project ->
                    val held = if (hub.readOnly) null else menu(project, group.getOrNull(i - 1), group.getOrNull(i + 1))
                    ProjectRowLine(project, abouts[project.row], shown.headed, held) { onOpen(project.name) }
                }
            }
        }
    }
}

// open is null for a group that does not fold.
@Composable
private fun GroupHead(state: ProgressState, size: Int, open: Boolean?, onToggle: () -> Unit) = SectionHeader(
    state.label,
    count = open?.let { size.toString() },
    open = open,
    onToggle = onToggle.takeIf { open != null }
)

@Composable
internal fun ProjectsPage(
    hub: Hub,
    st: CodexState,
    act: ProjectActions,
    sheets: BoardSheets,
    onOpen: (String) -> Unit,
    onRetry: () -> Unit
) {
    val list = hub.board.rows(st.items).list
    var renaming by remember { mutableStateOf<String?>(null) }
    when {
        !st.loaded -> LoadingRows("Loading projects")
        neverSynced(st) -> EmptyState("The projects could not be loaded", hint = "They are safe.", small = false) {
            RetryLoad(onRetry)
        }
        list.isEmpty() -> EmptyState(
            "Put tasks that belong together in a project",
            small = false,
            action = if (hub.readOnly) {
                null
            } else {
                { Button("New project", { sheets.naming = true }, variant = ButtonVariant.Filled) }
            }
        )
        else -> ProjectList(hub, st, list, onOpen) { project, before, after ->
            // A status comes from the tasks, so a project only moves among those with its own.
            val to = { near: Project? -> near?.let { { act.place(project.name, list, list.indexOf(it)) } } }
            ProjectMenu(to(before), to(after), { renaming = project.name }, { act.remove(project.name) })
        }
    }
    if (sheets.naming) {
        TextDialog("New project", "", "Create", { name ->
            sheets.naming = false
            act.make(name)?.let(onOpen)
        }, { sheets.naming = false })
    }
    renaming?.let { name -> RenameDialog(name, act, { renaming = null }) }
}

@Composable
internal fun RenameDialog(name: String, act: ProjectActions, onClose: () -> Unit, onDone: (String) -> Unit = {}) =
    TextDialog("Rename project", name, "Rename", { typed ->
        onClose()
        act.rename(name, typed)?.let(onDone)
    }, onClose)
