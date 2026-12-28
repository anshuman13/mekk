package no.pradhan.agentview.nativeapp.codex.meetings

import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.CodexOps
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.meetings.after.AfterPart

// Where a tap on a meeting's row leads. all is the page with every meeting that was held.
internal class MeetingRoutes(
    val open: (Row) -> Unit,
    val notes: (Row) -> Unit,
    val person: (String) -> Unit,
    val all: () -> Unit
)

// What the parts of a meeting's page share.

// Where the page leads. part is a page behind the meeting's own.
internal class MeetingMoves(
    val back: () -> Unit,
    val meeting: (Row) -> Unit,
    val part: (Row, AfterPart) -> Unit,
    val person: (String) -> Unit,
    val series: (String) -> Unit,
    val task: (Row) -> Unit
)

internal class MeetingCtx(
    val hub: Hub,
    val st: CodexState,
    val m: Row,
    val now: Long,
    val actions: TaskActions,
    val ops: CodexOps,
    val to: MeetingMoves
)

// What is known before a meeting: the points to raise in it, and what is open from the times before.
internal class MeetingPrep(val points: List<Row>, val prior: List<Prior>, val questions: List<Question>)
