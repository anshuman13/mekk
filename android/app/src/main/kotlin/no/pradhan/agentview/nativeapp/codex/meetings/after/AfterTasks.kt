package no.pradhan.agentview.nativeapp.codex.meetings.after

import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import kotlinx.coroutines.flow.first
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.meetings.ActionMenu
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingCtx
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RowLead

// The tasks that wait for a yes, each with a tick. The buttons for all of them are at the bottom of the page.
@Composable
private fun ApproveRow(r: Row, c: MeetingCtx, on: Boolean, onOpen: () -> Unit) {
    val act = !c.hub.readOnly
    ItemRow(
        taskTitle(r),
        { if (act) onOpen() },
        RowLead.Tick(on),
        wraps = true,
        time = approveLine(r, c.now),
        onRing = if (act) ({ c.hub.after.tick(c.m.key, r.key) }) else null,
        ringLabel = if (on) "Take the tick away" else "Tick",
        menu = { close -> ActionMenu(r, c, close) }
    )
}

internal fun LazyListScope.approveSection(c: MeetingCtx, ticks: Ticks, onOpen: (Row) -> Unit) {
    if (ticks.tasks.isEmpty()) return
    item(key = "approve") { GroupName("Are these yours?", first = true) }
    items(ticks.tasks, key = { "approve-${it.key}" }) { r -> ApproveRow(r, c, r in ticks.on) { onOpen(r) } }
}

@Composable
internal fun ApproveButtons(c: MeetingCtx, ticks: Ticks) {
    FootButton("None are mine", { c.actions.noneMine(ticks.tasks) })
    FootButton("Add these", { c.actions.approve(ticks.on) }, filled = true, enabled = ticks.on.isNotEmpty())
}
