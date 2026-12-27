package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.TabItem
import io.github.anshuman13.tilework.Tabs
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.rememberCopyText
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.viewLink
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.board.look.DisplaySheet
import no.pradhan.agentview.nativeapp.codex.board.look.LookFilter
import no.pradhan.agentview.nativeapp.codex.board.look.Pass
import no.pradhan.agentview.nativeapp.codex.board.look.Tab
import no.pradhan.agentview.nativeapp.codex.neverSynced
import no.pradhan.agentview.nativeapp.ui.RetryLoad
import no.pradhan.agentview.nativeapp.codex.Row as ItemRow

private val TABS = Tab.entries.map { TabItem(it.name, it.label) }

// Where the Board leads: a task, a new one, and loading again.
class BoardLinks(val open: (ItemRow) -> Unit, val add: () -> Unit, val retry: () -> Unit)

// Where a project leads: back, itself under a new name, a task, and a new task in it.
class ProjectLinks(
    val back: () -> Unit,
    val renamed: (String) -> Unit,
    val open: (ItemRow) -> Unit,
    val add: (String) -> Unit
)

// Where the search leads. make is null when nothing may change.
class FindLinks(
    val back: () -> Unit,
    val open: (ItemRow) -> Unit,
    val make: ((String) -> Unit)?,
    val everything: (String) -> Unit
)

// The menu of the Tasks and the Projects page.
@Composable
internal fun SideMore(side: BoardSide, sheets: BoardSheets, onFind: () -> Unit) {
    val copy = rememberCopyText()
    RoundMore { close ->
        MenuItem("Find in view", "search", {
            close()
            onFind()
        })
        MenuItem("Display options", "sliders", {
            close()
            sheets.display = true
        })
        MenuSeparator()
        MenuItem("Copy link", "chain", {
            close()
            copy(viewLink(side.route), "Link")
        })
    }
}

@Composable
internal fun BoardHeader(hub: Hub, sheets: BoardSheets, onFind: () -> Unit, onAdd: () -> Unit) =
    SideHeader(hub, BoardSide.Tasks, hub.board.tasks) {
        if (!hub.readOnly) RoundAction("compose", "New task", onAdd)
        SideMore(BoardSide.Tasks, sheets, onFind)
    }

@Composable
internal fun BoardPage(hub: Hub, st: CodexState, sheets: BoardSheets, links: BoardLinks) {
    val place = hub.board
    val rows = place.rows(st.items)
    val look = place.look
    when {
        !st.loaded -> LoadingRows("Loading tasks")
        neverSynced(st) -> EmptyState("The Board could not be loaded", hint = "Your tasks are safe.", small = false) {
            RetryLoad(links.retry)
        }
        else -> {
            val groups = remember(rows, look) { rows.groups(look, System.currentTimeMillis()) }
            val tabs = @Composable {
                Tabs(
                    TABS,
                    look.tab.name,
                    { place.show(look.copy(tab = Tab.valueOf(it))) },
                    pills = true,
                    filtered = look.filters > 0,
                    filters = look.filters,
                    onFilter = { sheets.filter = true }
                )
            }
            TitledList(place.tasks, { SideTitle(hub, BoardSide.Tasks) }, tabs) {
                if (groups.isEmpty()) {
                    val clear = { place.show(look.copy(status = Pass(), projects = Pass())) }
                    val add = links.add.takeUnless { hub.readOnly || rows.all.isNotEmpty() }
                    item(key = "none") { NoTasks(clear.takeIf { look.filters > 0 }, add) }
                }
                taskGroups(groups, look, rows::projectOf, place::show, links.open)
            }
        }
    }
    if (sheets.filter) LookFilter(look, rows.projects, place::show) { sheets.filter = false }
    if (sheets.display) DisplaySheet(look, place::show) { sheets.display = false }
}

// onClear takes the filters away, when they hide the tasks.
@Composable
internal fun NoTasks(onClear: (() -> Unit)?, onAdd: (() -> Unit)?) = Box(Modifier.padding(top = Tokens.sp24)) {
    EmptyState(
        if (onClear != null) "No tasks match the filters" else "No tasks",
        action = when {
            onClear != null -> {
                { Button("Clear filters", onClear, variant = ButtonVariant.Outlined) }
            }
            onAdd != null -> {
                { Button("New task", onAdd, variant = ButtonVariant.Filled) }
            }
            else -> null
        }
    )
}
