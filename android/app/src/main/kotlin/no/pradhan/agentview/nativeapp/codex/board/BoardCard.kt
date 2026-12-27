package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import io.github.anshuman13.tilework.ROW_TITLE_LINES
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.ui.Stage
import no.pradhan.agentview.nativeapp.ui.StageMark
import no.pradhan.agentview.nativeapp.codex.Row as ItemRow

// The mark and the title of a row start here.
private val MARK_W = Tokens.touch + Tokens.sp4

// With text this large the status stands under the title, which else has no room beside it.
private const val LARGE_TEXT = 1.3f

internal val Column.stage get() = when (this) {
    Column.Unrefined -> Stage.Loose
    Column.Backlog -> Stage.Waiting
    Column.InProgress -> Stage.Half
    Column.Done -> Stage.Done
}

// A task in a list: its status mark, title, and in note its project and how many of its subtasks are done. The mark
// and a long press open the statuses, the rest the task. onMove is null when nothing may change. opens shows
// the arrow, with the status in words in end where the list does not say it.
@Composable
internal fun BoardRow(
    card: ItemRow,
    column: Column,
    note: String?,
    onMove: (() -> Unit)?,
    onOpen: () -> Unit,
    modifier: Modifier = Modifier,
    end: String? = null,
    opens: Boolean = false,
) {
    Row(modifier.fillMaxWidth().height(IntrinsicSize.Min).heightIn(min = Tokens.touch)) {
        val move = if (onMove == null) {
            Modifier
        } else {
            Modifier.clickable(role = Role.Button, onClickLabel = "Change status", onClick = onMove)
        }
        // The mark sits level with the first line of the title, also with large text.
        val line = with(LocalDensity.current) { Type.body.lineHeight.toDp() }
        Box(move.width(MARK_W).fillMaxHeight().padding(top = Tokens.sp6), contentAlignment = Alignment.TopCenter) {
            Box(Modifier.height(line), contentAlignment = Alignment.Center) {
                StageMark(column.stage, desc = column.label)
            }
        }
        Row(
            Modifier.weight(1f).combinedClickable(
                role = Role.Button,
                onClickLabel = "Open",
                onLongClickLabel = "Change status",
                onLongClick = onMove,
                onClick = onOpen
            ).padding(top = Tokens.sp6, end = Tokens.listPad, bottom = Tokens.sp6),
            horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)
        ) {
            val large = LocalDensity.current.fontScale > LARGE_TEXT
            val under = if (large) listOfNotNull(end, note).joinToString(" · ").ifEmpty { null } else note
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Tokens.gapXs)) {
                Text(
                    card.shownTitle,
                    style = Type.body,
                    color = palette.fg,
                    maxLines = ROW_TITLE_LINES,
                    overflow = TextOverflow.Ellipsis
                )
                if (under != null) Text(under, style = Type.meta, color = palette.fgMuted)
            }
            // Level with the first line of the title.
            if (opens) {
                Box(Modifier.height(line), contentAlignment = Alignment.Center) { RowEnd(end.takeUnless { large }) }
            }
        }
    }
}

internal val ItemRow.shownTitle get() = title?.ifBlank { null } ?: "Untitled"

// The status of a task or a project in words, and the arrow of a row that opens a page.
@Composable
internal fun RowEnd(status: String?) = Row(
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)
) {
    if (status != null) Text(status, style = Type.subheadline, color = palette.fgMuted)
    TileworkIcon("chevron-right", null, Tokens.iconSm, tint = palette.fgMuted)
}

// The row that the done tasks of a list are folded under.
@Composable
internal fun DoneRow(open: Boolean, onToggle: () -> Unit) = Row(
    Modifier.fillMaxWidth().heightIn(min = Tokens.touch)
        .clickable(role = Role.Button, onClickLabel = if (open) "Hide" else "Show", onClick = onToggle),
    verticalAlignment = Alignment.CenterVertically
) {
    Box(Modifier.width(MARK_W), contentAlignment = Alignment.Center) {
        TileworkIcon(if (open) "chevron-down" else "chevron-right", null, Tokens.icon, tint = palette.fgMuted)
    }
    Text(Column.Done.label, style = Type.body, color = palette.fg)
}
