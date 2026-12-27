package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextOverflow
import io.github.anshuman13.tilework.PropChip
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.codex.board.look.Look
import no.pradhan.agentview.nativeapp.ui.FoldName
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.codex.Row as ItemRow

internal const val PROJECT_ICON = "cube"

internal val Column.mark get() = when (this) {
    Column.Unrefined -> "mark-dotted"
    Column.Backlog -> "mark-empty"
    Column.InProgress -> "mark-half"
    Column.Done -> "mark-complete"
    Column.Canceled -> "mark-failed"
}

@Composable
internal fun Column.tint() = when (this) {
    Column.Unrefined, Column.Backlog -> palette.markOpen
    Column.InProgress -> palette.markGoing
    Column.Done -> palette.markDone
    Column.Canceled -> palette.fgMuted
}

internal val ItemRow.shownTitle get() = title?.ifBlank { null } ?: "Untitled"

// A name takes its whole line, so its middle is that of the mark.
private val WHOLE_LINE = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None)

// A row that opens something, its mark level with the first line of its name.
@Composable
internal fun MarkRow(
    title: String,
    onOpen: () -> Unit,
    lines: Int = 1,
    mark: (@Composable () -> Unit)? = null,
    under: (@Composable () -> Unit)? = null
) = Row(
    Modifier.fillMaxWidth().padding(horizontal = Tokens.sp4).clip(RoundedCornerShape(Tokens.radiusSheet))
        .clickable(role = Role.Button, onClick = onOpen).heightIn(min = Tokens.touch).padding(Tokens.sp6),
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)
) {
    val line = with(LocalDensity.current) { Type.body.lineHeight.toDp() }
    if (mark != null) Box(Modifier.height(line), contentAlignment = Alignment.Center) { mark() }
    Column(Modifier.weight(1f)) {
        Text(
            title,
            style = Type.body.copy(fontWeight = FontWeight.Medium, lineHeightStyle = WHOLE_LINE),
            color = palette.fg,
            maxLines = lines,
            overflow = TextOverflow.Ellipsis
        )
        under?.invoke()
    }
}

// A task in a list. under is a line of words below it, and project a chip.
@Composable
internal fun TaskRow(
    card: ItemRow,
    onOpen: () -> Unit,
    look: Look = Look(),
    project: String? = null,
    under: String? = null
) {
    val column = card.column
    val mark: @Composable () -> Unit = {
        TileworkIcon(column.mark, column.label, Tokens.icon, tint = column.tint())
    }
    val below: (@Composable () -> Unit)? = when {
        project != null -> {
            { PropChip(project, Modifier.padding(top = Tokens.sp3), icon = PROJECT_ICON) }
        }
        under != null -> {
            { Text(under, style = Type.meta, color = palette.fgQuiet) }
        }
        else -> null
    }
    MarkRow(card.shownTitle, onOpen, look.lines, mark.takeIf { look.showStatus }, below)
}

internal fun LazyListScope.taskGroups(
    groups: List<RowGroup>,
    look: Look,
    projectOf: (ItemRow) -> String?,
    onLook: (Look) -> Unit,
    onOpen: (ItemRow) -> Unit
) = groups.forEachIndexed { i, group ->
    item(key = "head:${group.key}") {
        if (group.open == null) {
            GroupName(group.label, first = i == 0)
        } else {
            FoldName(group.label.orEmpty(), first = i == 0, group.open) { onLook(look.copy(canceled = !group.open)) }
        }
    }
    if (group.open == false) return@forEachIndexed
    items(group.rows, key = { it.key }) { card ->
        TaskRow(card, { onOpen(card) }, look, projectOf(card).takeIf { look.showProject })
    }
}
