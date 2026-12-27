package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.runtime.Composable
import io.github.anshuman13.tilework.ChoiceRow
import io.github.anshuman13.tilework.Hairline
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.PickItem
import io.github.anshuman13.tilework.Picker
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.palette

// More projects than this get a search.
private const val FEW = 8

@Composable
internal fun statusItem(column: Column) = PickItem(column.key, column.label, column.mark, column.tint())

@Composable
internal fun projectItem(project: String, heading: String? = null) =
    PickItem(project, projectLabel(project), PROJECT_ICON, palette.fg, heading = heading)

@Composable
internal fun StatusPicker(current: Column, pick: (Column) -> Unit, onDismiss: () -> Unit) =
    Picker("Status", Column.entries.map { statusItem(it) }, setOf(current.key), { key ->
        onDismiss()
        Column.of(key)?.let(pick)
    }, onDismiss)

// One of the projects or none.
@Composable
internal fun ProjectPicker(projects: List<String>, current: String?, pick: (String?) -> Unit, onDismiss: () -> Unit) {
    // One that was just named has no other task yet.
    val all = listOf("") + (projects + listOfNotNull(current)).distinct()
    Picker("Project", all.map { projectItem(it) }, setOf(current.orEmpty()), { name ->
        onDismiss()
        pick(name.ifEmpty { null })
    }, onDismiss, search = all.size > FEW)
}

// The versions of a sketch, newest first. onNewest makes the one on show the newest again, where that can be done.
@Composable
internal fun VersionSheet(
    versions: List<Int>,
    current: Int,
    pick: (Int) -> Unit,
    onDismiss: () -> Unit,
    onNewest: (() -> Unit)? = null
) = Sheet(onDismiss, "Version", padded = false, action = { IconBtn("close", "Close", onDismiss) }) {
    versions.forEach { v ->
        ChoiceRow("Version $v", checked = v == current, onClick = {
            onDismiss()
            pick(v)
        })
    }
    if (onNewest != null) {
        Hairline()
        ListRow("Make version $current the newest", onClick = {
            onDismiss()
            onNewest()
        })
    }
}
