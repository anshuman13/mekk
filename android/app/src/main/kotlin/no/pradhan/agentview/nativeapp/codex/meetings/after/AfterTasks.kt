package no.pradhan.agentview.nativeapp.codex.meetings.after

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.Chevron
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MarkButton
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.TickMark
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.aboveSnacks
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingCtx
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle

// The tasks that wait for a yes, each with a tick, and one button for all of them. Three stand on the meeting's page,
// more have a page of their own.

@Composable
private fun ApproveRow(r: Row, c: MeetingCtx, on: Boolean, onOpen: () -> Unit) {
    val act = !c.hub.readOnly
    ListRow(
        taskTitle(r),
        approveLine(r, c.now),
        leading = if (act) ({ Tick(taskTitle(r), on) { c.hub.after.tick(c.m.key, r.key) } }) else null,
        trailing = if (act) ({ Chevron() }) else null,
        onClick = if (act) onOpen else null
    )
}

@Composable
private fun Tick(title: String, on: Boolean, onToggle: () -> Unit) = MarkButton(
    title,
    onToggle,
    Modifier.semantics {
        role = Role.Checkbox
        toggleableState = ToggleableState(on)
    }
) { TickMark(on) }

internal fun LazyListScope.approveSection(c: MeetingCtx, ticks: Ticks, onOpen: (Row) -> Unit) {
    val button = Approve.of(ticks.tasks.size, ticks.on.size, own = false) ?: return
    item(key = "approve") { SectionHeader(AfterPart.Tasks.label) }
    if (button !is Approve.Look) approveRows(c, ticks, onOpen)
    if (!c.hub.readOnly || button is Approve.Look) {
        item(key = "approve-button") {
            ButtonRow(Modifier.padding(vertical = Tokens.sp4)) { ApproveButton(c, ticks, button) }
        }
    }
}

private fun LazyListScope.approveRows(c: MeetingCtx, ticks: Ticks, onOpen: (Row) -> Unit) =
    items(ticks.tasks, key = { "approve-${it.key}" }) { r -> ApproveRow(r, c, r in ticks.on) { onOpen(r) } }

@Composable
private fun ApproveButton(c: MeetingCtx, ticks: Ticks, button: Approve, onAll: () -> Unit = {}) = Button(
    button.label,
    {
        when (button) {
            is Approve.Look -> c.to.part(c.m, AfterPart.Tasks)
            is Approve.Add -> c.actions.approve(ticks.on)
            Approve.NoneMine -> c.actions.noneMine(ticks.tasks)
        }
        // The page of the tasks has nothing left when all are handled.
        if (button == Approve.NoneMine || ticks.on.size == ticks.tasks.size) onAll()
    },
    variant = ButtonVariant.Filled
)

// All of them, with the button always in reach.
@Composable
internal fun TasksPart(c: MeetingCtx, v: AfterView) {
    var changing by rememberSaveable(c.m.key) { mutableStateOf<String?>(null) }
    PartPage(c, AfterPart.Tasks) {
        Column(Modifier.fillMaxSize()) {
            LazyColumn(Modifier.weight(1f).fillMaxWidth(), contentPadding = PaddingValues(vertical = Tokens.sp4)) {
                approveRows(c, v.ticks) { changing = it.key }
                if (v.ticks.tasks.isEmpty()) item(key = "none") { EmptyState("No tasks wait for a yes") }
            }
            val button = Approve.of(v.ticks.tasks.size, v.ticks.on.size, own = true)
            if (button != null && !c.hub.readOnly) {
                ButtonRow(Modifier.aboveSnacks(c.hub.shell.snackFloor).padding(vertical = Tokens.sp6)) {
                    ApproveButton(c, v.ticks, button, c.to.back)
                }
            }
        }
    }
    ChangeOf(c, v.ticks, changing) { changing = null }
}
