package no.pradhan.agentview.nativeapp.codex.sheets

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import io.github.anshuman13.tilework.EmptyState
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.DeepLink
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.askCodex
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.ReplyOps
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.chatSessionOf
import no.pradhan.agentview.nativeapp.codex.meetings.peopleOf
import no.pradhan.agentview.nativeapp.codex.meetings.safeHref
import no.pradhan.agentview.nativeapp.codex.overview.askPerson
import no.pradhan.agentview.nativeapp.codex.overview.asked
import no.pradhan.agentview.nativeapp.codex.rememberHeld
import no.pradhan.agentview.nativeapp.codex.taskChatPrompt
import no.pradhan.agentview.nativeapp.codex.taskMeeting
import no.pradhan.agentview.nativeapp.codex.tasks.noteOf
import no.pradhan.agentview.nativeapp.codex.tasks.sourceLink
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.ui.WhereHeader

// How many names the picker of a person has.
private const val NAMES = 40

internal class TaskWays(val back: () -> Unit, val meeting: (Row) -> Unit, val open: (Row) -> Unit)

// The page of the task with this key.
@Composable
internal fun TaskScreen(
    hub: Hub,
    st: CodexState,
    key: String,
    now: Long,
    actions: TaskActions,
    replies: ReplyOps,
    ways: TaskWays
) {
    val row = st.items.firstOrNull { it.key == key && !it.deleted }
    if (row == null) {
        Column(Modifier.fillMaxSize()) {
            WhereHeader("checklist", "Tasks", ways.back)
            EmptyState("This task is gone", small = false)
        }
        return
    }
    val draft = TaskDraft(rememberHeld(hub, row, "title"), rememberHeld(hub, row, "text"))
    val meeting = taskMeeting(row, st.meetings)
    val people = remember(st.items, st.meetings) { namesOf(st) }
    val give = { r: Row ->
        hub.askCodex(taskChatPrompt(r.id, taskTitle(r), noteOf(r.text.orEmpty()), r.sourceUrl), r.profile)
        Unit
    }
    val to = TaskMoves(ways.back, give, meeting, people, rememberSource(hub, row, meeting, ways), ways.open)
    TaskPage(TaskCtx(hub, row, draft, now, actions, replies, to))
}

// The people of your tasks and meetings.
internal fun namesOf(st: CodexState): List<String> {
    val ours = st.items.mapNotNull { r -> if (asked(r)) askPerson(r) else r.str("assignee")?.trim() }
    val met = st.meetings.filterNot { it.deleted }.sortedByDescending { it.startsAt ?: 0L }.take(
        NAMES
    ).flatMap(::peopleOf)
    return (ours.filter { it.isNotEmpty() }.sorted() + met).distinct().take(NAMES)
}

// The meeting, the session or the message the task came from; null when there is nothing to open.
@Composable
private fun rememberSource(hub: Hub, row: Row, meeting: Row?, ways: TaskWays): TaskSourceLink? {
    val uri = LocalUriHandler.current
    val scope = rememberCoroutineScope()
    val session = chatSessionOf(row.sourceUrl)
    val href = safeHref(row.sourceUrl)
    return when {
        meeting != null -> TaskSourceLink("Open the meeting", "calendar") { ways.meeting(meeting) }
        session != null -> TaskSourceLink("Open the session", "comment-discussion") {
            scope.launch { if (hub.openSaved(session)) hub.link.value = DeepLink(view = "agents") }
        }
        href != null -> TaskSourceLink("Open in ${sourceLink(row).label}", "link-external") { uri.openUri(href) }
        else -> null
    }
}
