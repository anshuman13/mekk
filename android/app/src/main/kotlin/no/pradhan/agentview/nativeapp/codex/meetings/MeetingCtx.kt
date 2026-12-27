package no.pradhan.agentview.nativeapp.codex.meetings

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.focus.FocusRequester
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.CodexOps
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.DigestGroup
import no.pradhan.agentview.nativeapp.codex.HeldField
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.meetings.after.AfterPart

// Where a tap on a meeting's row leads. all is the page with every meeting, approve the same with only those that have
// tasks to approve.
internal class MeetingRoutes(
    val open: (Row) -> Unit,
    val notes: (Row) -> Unit,
    val person: (String) -> Unit,
    val all: () -> Unit,
    val approve: () -> Unit
)

// What the parts of a meeting's page share.

// Where the page leads. earlier has all meetings of a series, part is a page behind the meeting's own.
internal class MeetingMoves(
    val back: () -> Unit,
    val meeting: (Row) -> Unit,
    val part: (Row, AfterPart) -> Unit,
    val person: (String) -> Unit,
    val series: (String) -> Unit,
    val earlier: (String) -> Unit,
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

// The meeting as the page shows it. all is every action it left, prep what is known before it.
internal class MeetingView(
    val state: MState,
    val all: List<Row>,
    val prep: MeetingPrep?,
    val room: String?,
    val notes: HeldField,
    val folds: MeetingFolds
)

internal class MeetingPrep(
    val waits: Waits,
    val prior: List<Prior>,
    val tasks: List<Row>,
    val questions: List<Question>,
    val groups: List<DigestGroup>,
    val dm: Row?
)

internal const val MORE = "more"
internal const val CONTEXT = "context"
internal const val UNASSIGNED = "unassigned"
internal const val NOT_YOURS = "not-yours"

// Which parts are open.
internal class MeetingFolds(openS: MutableState<List<String>>) {
    private var opened by openS

    fun isOpen(key: String) = key in opened

    fun toggle(key: String) { opened = if (key in opened) opened - key else opened + key }
}

@Composable
internal fun rememberMeetingFolds(key: String) =
    MeetingFolds(rememberSaveable(key) { mutableStateOf<List<String>>(emptyList()) })

// Notes that were there once stay on the page while they are cleared.
@Composable
internal fun rememberNotesShown(m: Row, notes: HeldField): MutableState<Boolean> {
    val written = !m.str("notes").isNullOrEmpty() || notes.typed.isNotEmpty()
    val shown = rememberSaveable(m.key) { mutableStateOf(written) }
    LaunchedEffect(written) { if (written) shown.value = true }
    return shown
}

internal const val NOTES_KEY = "my-notes"
internal const val DECISIONS_KEY = "text-Decisions"

internal class MeetingScroll(
    val list: LazyListState,
    val notes: FocusRequester,
    private val scope: CoroutineScope
) {
    fun to(key: Any) {
        scope.launch {
            withFrameNanos { }
            list.scrollToKey(key)
        }
    }

    fun toNotes() {
        scope.launch {
            withFrameNanos { }
            if (list.scrollToKey(NOTES_KEY)) notes.requestFocus()
        }
    }
}

private suspend fun LazyListState.scrollToKey(key: Any): Boolean {
    var found = layoutInfo.visibleItemsInfo.firstOrNull { it.key == key }
    while (found == null && canScrollForward) {
        val last = layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: break
        scrollToItem(maxOf(last, firstVisibleItemIndex + 1))
        found = layoutInfo.visibleItemsInfo.firstOrNull { it.key == key }
    }
    found?.let { animateScrollToItem(it.index) }
    return found != null
}
