package no.pradhan.agentview.nativeapp.sessions

import no.pradhan.agentview.nativeapp.sessions.all.Filter
import no.pradhan.agentview.nativeapp.sessions.all.timeGroups

// What Sessions lists. The rules of All sessions are in all/AllChatsLogic.kt.

// How many sessions of a project show. All of them are on its page.
private const val PROJECT_ROWS = 5

// project: null for a day. more: there are more than show here.
class ListGroup(val label: String, val rows: List<SessionEntry>, val project: String? = null, val more: Boolean = false)

// Every chat that waits for you, longest first. One you put off is not among them.
fun SessionGroups.waiting() = needs.filter { it.state == ChatState.Needs }

// The projects, the one used last first.
fun SessionGroups.projects(): List<String> =
    withBuilds(all).groupBy { it.project }.entries.sortedByDescending { (_, of) -> of.maxOf { it.used } }.map { it.key }

// Every session that fits the project and the status. In a project those that need you come first, then the pinned
// ones, then the last used. While nothing is chosen a project shows a few, and one that rests for days only what is
// pinned or failed.
fun listGroups(groups: SessionGroups, project: String?, filter: Filter, byDay: Boolean, now: Long): List<ListGroup> {
    val taken = withBuilds(groups.all).filter { (project == null || it.project == project) && filter.takes(it.mark()) }
    if (byDay) {
        return timeGroups(taken.sortedByDescending { it.used }, now) { it.used }.filter { it.open }
            .map { ListGroup(it.label, it.rows) }
    }
    val every = project != null || filter != Filter.All
    return taken.groupBy { it.project }.entries.sortedByDescending { (_, of) -> of.maxOf { it.used } }
        .mapIndexed { i, (key, of) ->
            val rows = of.sortedWith(FIRST)
            val few = when {
                every -> rows
                i >= FRESH && idle(of, now) -> rows.filter { it.pinned || it.mark() == ChatState.Failed }
                else -> rows.take(maxOf(PROJECT_ROWS, rows.count { it.mark() == ChatState.Needs }))
            }
            ListGroup(folderName(key), few, key, more = few.size < rows.size)
        }.filter { it.rows.isNotEmpty() }
}

private val FIRST = compareByDescending<SessionEntry> { it.mark() == ChatState.Needs }
    .thenByDescending { it.pinned }
    .thenByDescending { it.used }

// A project with no open chat and nothing for two days is at rest. The two used last always show.
private const val FRESH = 2
private const val IDLE_MS = 2 * 86_400_000L

private fun idle(chats: List<SessionEntry>, now: Long) =
    chats.none { it.open } && now - chats.maxOf { it.used } > IDLE_MS

// Every chat of a project, the last used first.
fun SessionGroups.inProject(project: String) =
    withBuilds(all).filter { it.project == project }.sortedByDescending { it.at }

// What the row of a chat says about it and the builds under it: what asks most of you first. A failed one says so also
// after you have seen it.
fun SessionEntry.mark(): ChatState? =
    (listOf(this) + builds).mapNotNull { it.chat.needsState() }.minByOrNull { MARKS.indexOf(it) }

private val MARKS =
    listOf(ChatState.Needs, ChatState.Later, ChatState.Failed, ChatState.Running, ChatState.Done)
