package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.TextDialog
import io.github.anshuman13.tilework.Toggle
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.setFixChecks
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

// The list of projects.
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
        else -> LazyColumn(
            Modifier.fillMaxSize(),
            hub.board.projects,
            contentPadding = PaddingValues(bottom = Tokens.sp16)
        ) {
            itemsIndexed(list, key = { _, p -> p.name }) { i, project ->
                val move = { by: Int -> { act.shift(project.name, list, by) } }
                val menu = ProjectMenu(
                    // The finished ones stay last.
                    move(-1).takeIf { list.getOrNull(i - 1)?.isDone == project.isDone },
                    move(1).takeIf { list.getOrNull(i + 1)?.isDone == project.isDone },
                    { renaming = project.name },
                    { act.remove(project.name) }
                )
                ProjectLine(project, menu.takeUnless { hub.readOnly }) { onOpen(project.name) }
            }
            item(key = "fixes") { FixChecksRow(hub) }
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
private fun FixChecksRow(hub: Hub) {
    val on by hub.fixChecks.collectAsStateWithLifecycle()
    ListRow(
        "Fix my failing checks",
        "A chat starts for each check that fails",
        toggle = Toggle(on, enabled = !hub.readOnly, hub::setFixChecks)
    )
}

@Composable
internal fun RenameDialog(name: String, act: ProjectActions, onClose: () -> Unit, onDone: (String) -> Unit = {}) =
    TextDialog("Rename project", name, "Rename", { typed ->
        onClose()
        act.rename(name, typed)?.let(onDone)
    }, onClose)
