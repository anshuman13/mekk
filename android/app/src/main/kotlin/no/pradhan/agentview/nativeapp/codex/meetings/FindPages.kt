package no.pradhan.agentview.nativeapp.codex.meetings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.color
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.liveRows
import no.pradhan.agentview.nativeapp.codex.neverSynced
import no.pradhan.agentview.nativeapp.codex.tasks.matchesProfile
import no.pradhan.agentview.nativeapp.sessions.row
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.WhereHeader

// The pages behind Meetings and their routes. Earlier and Decisions have their name in the header; the others, whose
// route starts with MEETING_PAGES, only a way back, with the title on the page.

const val FIND_ROUTES = "meetings:"
const val ALL_MEETINGS = FIND_ROUTES + "all"

// Earlier with only those that have tasks to approve.
const val TO_APPROVE = "$ALL_MEETINGS#approve"
const val DECISIONS_ROUTE = FIND_ROUTES + "decided"
const val MEETING_PAGES = FIND_ROUTES + "page:"
const val WEEK_ROUTE = MEETING_PAGES + "week"
const val TIME_ROUTE = MEETING_PAGES + "time"
const val TOPICS_ROUTE = MEETING_PAGES + "topics"
const val TOPIC_ROUTE = MEETING_PAGES + "topic:"

fun findTitle(route: String) = when {
    route.startsWith(ALL_MEETINGS) -> "Earlier"
    route == DECISIONS_ROUTE -> "Decisions"
    route == WEEK_ROUTE -> "Week"
    route == TIME_ROUTE -> "Time in meetings"
    else -> "Topics"
}

// Where these pages lead.
internal class FindLinks(val push: (String) -> Unit, val pop: () -> Unit) {
    fun meeting(m: Row) = push("meeting:${m.key}")

    fun notes(m: Row) = push("meeting:${m.key}#notes")

    fun decided(d: LoggedDecision) = push(decidedRoute(d.meeting.key, d.at))
}

private const val DECIDED = "decided="

private fun decidedRoute(key: String, at: Int) = "meeting:$key#$DECIDED$at"

// Which decision a meeting was opened at.
internal fun decidedOf(anchor: String?): Int? =
    anchor?.takeIf { it.startsWith(DECIDED) }?.removePrefix(DECIDED)?.toIntOrNull()

@Composable
internal fun FindPages(page: FindPage, route: String, st: CodexState, moves: FindMoves) {
    if (noMeetings(st)) {
        val scope = rememberCoroutineScope()
        return Column(Modifier.fillMaxSize()) {
            if (route.startsWith(MEETING_PAGES)) PageHeader("", onBack = page.links.pop)
            NotLoaded { scope.launch { page.hub.codex.sync() } }
        }
    }
    when {
        route.startsWith(ALL_MEETINGS) -> AllMeetings(page, route.substringAfter('#', HeldFilter.All.code))
        route == DECISIONS_ROUTE -> AllDecisions(page)
        route == WEEK_ROUTE -> WeekPage(page, moves.task)
        route == TIME_ROUTE -> TimePage(page, moves.series)
        route.startsWith(TOPIC_ROUTE) -> TopicPage(page, route.removePrefix(TOPIC_ROUTE), moves.claim)
        else -> TopicsPage(page, moves.series)
    }
}

internal class FindMoves(val task: (Row) -> Unit, val series: (String) -> Unit, val claim: (Row) -> Unit)

// The meetings have never been read, so nothing can be said about them.
internal fun noMeetings(st: CodexState) = neverSynced(st) && liveRows(st.meetings).isEmpty()

// What the pages behind Meetings share. meetings are those of the shown profile.
internal class FindPage(
    val hub: Hub,
    st: CodexState,
    val meetings: List<Row>,
    val profile: String?,
    val now: Long,
    val links: FindLinks
) {
    val items = st.items
    val briefs = st.briefs
    val facts = st.facts
    val minute get() = now / MINUTE_MS

    @Composable
    fun rememberLog(): List<LoggedDecision> = remember(meetings, briefs, minute) {
        settled(loggedDecisions(heldMeetings(meetings, now)), briefs)
    }
}

@Composable
internal fun rememberFindPage(hub: Hub, st: CodexState, profile: String?, now: Long, links: FindLinks): FindPage {
    val mine = remember(st.meetings, profile) { st.meetings.filter { matchesProfile(profile, it) } }
    return FindPage(hub, st, mine, profile, now, links)
}

// A page with a way back and its title over what it shows.
@Composable
internal fun TitledPage(
    title: String,
    under: String,
    onBack: () -> Unit,
    menu: (@Composable () -> Unit)? = null,
    content: LazyListScope.() -> Unit
) = Column(Modifier.fillMaxSize()) {
    WhereHeader("calendar", "Meetings", onBack, menu?.let { { it() } })
    LazyColumn(Modifier.weight(1f).fillMaxWidth(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
        item(key = "title") {
            Column(Modifier.padding(bottom = Tokens.sp4)) {
                LargeTitle(title)
                if (under.isNotEmpty()) PageLine(under)
            }
        }
        content()
    }
}

@Composable
internal fun GonePage(onBack: () -> Unit) = TitledPage("Meeting", "This meeting is gone", onBack) {}

// The rows of the months that are open, each month under its name, then the line that opens one more.
internal fun <T> LazyListScope.monthRows(
    months: List<MonthRows<T>>,
    open: Int,
    key: (T) -> String,
    heading: @Composable (String) -> Unit,
    onMore: () -> Unit,
    row: @Composable (T) -> Unit
) {
    months.take(open).forEach { m ->
        item(key = "month-${m.label}") { heading(m.label) }
        items(m.rows, key = { "row-${key(it)}" }) { row(it) }
    }
    olderLabel(months, open)?.let { item(key = "older") { MoreRow(it, onMore, icon = "chevron-right") } }
}

// What a page says when it has nothing for the words, with the ways on.
@Composable
internal fun ColumnScope.NothingSaid(text: String) =
    Text(text, Modifier.padding(bottom = Tokens.sp8), style = Type.body, color = palette.fg)
