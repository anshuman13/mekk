package no.pradhan.agentview.nativeapp.codex.board

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.PropChip
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextDialog
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.board.look.Listing
import no.pradhan.agentview.nativeapp.codex.board.look.ListingSheet
import no.pradhan.agentview.nativeapp.codex.neverSynced
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.RetryLoad

internal val ProgressState.mark get() = when (this) {
    ProgressState.Todo -> "hexagon"
    ProgressState.Going -> "hexagon-half"
    ProgressState.Done -> "hexagon-done"
}

@Composable
internal fun ProgressState.tint() = when (this) {
    ProgressState.Todo -> palette.markOpen
    ProgressState.Going -> palette.markGoing
    ProgressState.Done -> palette.markDone
}

@Composable
internal fun ProjectsMenu(hub: Hub, sheets: BoardSheets, close: () -> Unit) {
    if (!hub.readOnly) {
        MenuItem("New project", "add", {
            close()
            sheets.naming = true
        })
    }
    ViewItems("projects", sheets, { sheets.words = "" }, close)
}

@Composable
private fun ProjectItem(project: Project, about: String?, listing: Listing, onOpen: () -> Unit) {
    val progress = project.progress
    val cube = @Composable { TileworkIcon(PROJECT_ICON, null, Tokens.icon, tint = palette.markPlain) }
    MarkRow(project.label, onOpen, listing.lines, cube) {
        if (about != null && listing.about) {
            Text(about, style = Type.meta, color = palette.fgQuiet, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
        if (listing.status) {
            val state = progress.state
            PropChip("${progress.percent}%", Modifier.padding(top = Tokens.sp3), state.mark, state.tint())
        }
    }
}

@Composable
private fun ProjectList(hub: Hub, st: CodexState, sheets: BoardSheets, onOpen: (String) -> Unit) {
    val place = hub.board
    val listing = place.listing
    val rows = place.rows(st.items)
    val words = sheets.words
    val groups = remember(rows, listing, words) {
        listing.groups(rows.list.filter { it.name.contains(words.orEmpty().trim(), ignoreCase = true) })
    }
    val abouts = remember(rows) {
        rows.projectRows.associate { it.id to it.text?.trim()?.lineSequence()?.first()?.ifEmpty { null } }
    }
    TitledList(place.projects) {
        if (words != null) {
            item(key = "find") {
                SearchField(words, { sheets.words = it }, "Find a project", focus = true, raised = true)
            }
        }
        if (groups.isEmpty()) {
            val add = { sheets.naming = true }
            item(key = "none") { NoProjects(add.takeUnless { hub.readOnly || rows.list.isNotEmpty() }) }
        }
        groups.forEachIndexed { i, (state, group) ->
            item(key = "head:${state?.key}") { GroupName(state?.label, first = i == 0) }
            items(group, key = { "project:${it.name}" }) { project ->
                ProjectItem(project, abouts[project.row], listing) { onOpen(project.name) }
            }
        }
    }
}

@Composable
private fun NoProjects(onAdd: (() -> Unit)?) = Box(Modifier.padding(top = Tokens.sp24)) {
    EmptyState(
        "No projects",
        action = onAdd?.let { add -> { Button("New project", add, variant = ButtonVariant.Filled) } }
    )
}

@Composable
internal fun ProjectsPage(
    hub: Hub,
    st: CodexState,
    act: ProjectActions,
    sheets: BoardSheets,
    onOpen: (String) -> Unit,
    onRetry: () -> Unit
) {
    BackHandler(sheets.words != null) { sheets.words = null }
    when {
        !st.loaded -> LoadingRows("Loading projects")
        neverSynced(st) -> EmptyState("The projects could not be loaded", hint = "They are safe.", small = false) {
            RetryLoad(onRetry)
        }
        else -> ProjectList(hub, st, sheets, onOpen)
    }
    if (sheets.display) ListingSheet(hub.board.listing, hub.board::show) { sheets.display = false }
    if (sheets.naming) {
        TextDialog("New project", "", "Create", { name ->
            sheets.naming = false
            act.make(name)?.let(onOpen)
        }, { sheets.naming = false })
    }
}
