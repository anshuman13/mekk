package no.pradhan.agentview.nativeapp.codex.meetings

import androidx.compose.runtime.Composable
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.style.TextDecoration
import io.github.anshuman13.tilework.SwipeAction
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.later
import no.pradhan.agentview.nativeapp.chat.chats.line
import no.pradhan.agentview.nativeapp.codex.NOT_MINE
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.endText
import no.pradhan.agentview.nativeapp.codex.firstName
import no.pradhan.agentview.nativeapp.codex.nextNine
import no.pradhan.agentview.nativeapp.codex.tasks.End
import no.pradhan.agentview.nativeapp.codex.tasks.isClosed
import no.pradhan.agentview.nativeapp.codex.tasks.isLive
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RingState
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.laterSwipe

// The actions a meeting left, with their ring.

private const val TO_CONFIRM = "To confirm"

// What is open, then what you have not confirmed, then what is done.
fun yourActions(all: List<Row>): List<Row> =
    all.filter { it.status in ACTION_ORDER }.sortedBy { ACTION_ORDER.indexOf(it.status) }

private val ACTION_ORDER = listOf("open", "suggested", "done")

// What the ring of an action does.
private fun mainStep(r: Row, actions: TaskActions): SwipeAction? = when (r.status) {
    "open" -> SwipeAction("Done", "check") { actions.done(r) }
    "done" -> SwipeAction("Not done", "discard") { actions.reopen(r) }
    "suggested" -> SwipeAction("Add", "add") { actions.accept(r) }
    "unassigned" -> SwipeAction("Take it", "add") { actions.accept(r) }
    "dismissed" -> SwipeAction("Restore", "discard") { actions.restore(r) }
    else -> null
}

private fun sideStep(r: Row, c: MeetingCtx): SwipeAction? = when (r.status) {
    "open" -> laterSwipe { c.actions.later(r, nextNine(c.now, r.profile)) }
    "suggested", "unassigned" -> SwipeAction("Not mine", "circle-slash") { c.actions.dismiss(r, NOT_MINE) }
    else -> null
}

private fun actionRing(r: Row) = when {
    isClosed(r) -> RingState.Done
    r.status == "suggested" -> RingState.NeedsYou
    else -> RingState.Task
}

private fun actionLine(r: Row): String {
    val who = r.str("assignee")?.ifBlank { null }?.let { firstName(displayName(it)) }
    return when {
        isDropped(r) -> DROPPED_META
        r.status == "suggested" -> listOfNotNull(TO_CONFIRM, who).joinToString(" · ")
        else -> who.orEmpty()
    }
}

@Composable
private fun actionTitle(r: Row): AnnotatedString {
    val style = if (isClosed(
            r
        )
    ) {
        SpanStyle(palette.fgMuted, textDecoration = TextDecoration.LineThrough)
    } else {
        SpanStyle()
    }
    return AnnotatedString(taskTitle(r), style)
}

@Composable
internal fun ActionRow(r: Row, c: MeetingCtx) {
    val act = !c.hub.readOnly
    val main = mainStep(r, c.actions)?.takeIf { act }
    ItemRow(
        actionTitle(r),
        { c.to.task(r) },
        RowLead.Ring(actionRing(r)),
        line = actionLine(r),
        time = if (isLive(r)) endText(r, End.Day, c.now) else null,
        onRing = main?.onSwipe,
        ringLabel = main?.label.orEmpty(),
        start = main.takeIf { r.status == "open" || r.status == "suggested" },
        end = sideStep(r, c)?.takeIf { act },
        menu = { close -> ActionMenu(r, c, close) }
    )
}
