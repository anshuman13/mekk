package no.pradhan.agentview.nativeapp.app

import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.PageHeader
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.askCodex
import no.pradhan.agentview.nativeapp.chat.chats.id
import no.pradhan.agentview.nativeapp.codex.CodexOps
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.PageAsk
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.jobName
import no.pradhan.agentview.nativeapp.codex.jobs.JobPageView
import no.pradhan.agentview.nativeapp.codex.jobs.RoutineNav
import no.pradhan.agentview.nativeapp.codex.jobs.RoutinesPage
import no.pradhan.agentview.nativeapp.codex.meetings.ALL_MEETINGS
import no.pradhan.agentview.nativeapp.codex.meetings.FIND_ROUTES
import no.pradhan.agentview.nativeapp.codex.meetings.FindLinks
import no.pradhan.agentview.nativeapp.codex.meetings.FindMoves
import no.pradhan.agentview.nativeapp.codex.meetings.FindPages
import no.pradhan.agentview.nativeapp.codex.meetings.GoneMeeting
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingCtx
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingMoves
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingPage
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingRoutes
import no.pradhan.agentview.nativeapp.codex.meetings.NotesPage
import no.pradhan.agentview.nativeapp.codex.meetings.PersonDoes
import no.pradhan.agentview.nativeapp.codex.meetings.PersonPage
import no.pradhan.agentview.nativeapp.codex.meetings.SeriesPage
import no.pradhan.agentview.nativeapp.codex.meetings.after.AfterPage
import no.pradhan.agentview.nativeapp.codex.meetings.after.AfterPart
import no.pradhan.agentview.nativeapp.codex.meetings.after.MeetingPartPage
import no.pradhan.agentview.nativeapp.codex.meetings.after.hasSummary
import no.pradhan.agentview.nativeapp.codex.meetings.after.isOver
import no.pradhan.agentview.nativeapp.codex.meetings.after.partOf
import no.pradhan.agentview.nativeapp.codex.meetings.after.partRoute
import no.pradhan.agentview.nativeapp.codex.meetings.decidedOf
import no.pradhan.agentview.nativeapp.codex.meetings.findTitle
import no.pradhan.agentview.nativeapp.codex.meetings.isOwnNotes
import no.pradhan.agentview.nativeapp.codex.meetings.meetings
import no.pradhan.agentview.nativeapp.codex.meetings.rememberFindPage
import no.pradhan.agentview.nativeapp.codex.needs.NEED_ROUTE
import no.pradhan.agentview.nativeapp.codex.overview.saidOf
import no.pradhan.agentview.nativeapp.codex.plan.On
import no.pradhan.agentview.nativeapp.codex.plan.PLAN_ROUTE
import no.pradhan.agentview.nativeapp.codex.sheets.TASK_ROUTE
import no.pradhan.agentview.nativeapp.codex.tasks.TASKS_ROUTE
import no.pradhan.agentview.nativeapp.codex.wiki.LibraryNav
import no.pradhan.agentview.nativeapp.codex.wiki.LibrarySheets
import no.pradhan.agentview.nativeapp.codex.wiki.ReviewListPage
import no.pradhan.agentview.nativeapp.codex.wiki.ReviewNav
import no.pradhan.agentview.nativeapp.codex.wiki.WikiIndexPage
import no.pradhan.agentview.nativeapp.codex.wiki.WikiPageView
import no.pradhan.agentview.nativeapp.codex.wiki.proposalProfile

// The pages the Mordin tab shows beyond Overview, Tasks and Board: Meetings, Wiki and Jobs with the pages under them.
// Meetings, Wiki and Jobs are tab roots, passed as the page value. A pushed route is "meeting:<key>" (ending in #notes
// to focus My notes, #part=<name> for a page behind it, #said=<query> to open the transcript searched for it, or
// #decided=<n> to mark a decision),
// "person:<name>", "wiki:<key>" (ending in #<claim id> to open a claim), "job:<key>", "series:<key>", "review" or a
// page of meetings/FindPages.kt.

private fun keyOf(route: String) = route.substringAfter(':')

fun routeTitle(route: String, st: CodexState): String = when {
    route == "meetings" -> "Meetings"
    route.startsWith(FIND_ROUTES) -> findTitle(route)
    route.startsWith("meeting:") -> "Meeting"
    route == "review" -> "Review"
    route == "wiki" || route.startsWith("wiki:") -> "Library"
    route == "jobs" -> "Routines"
    route.startsWith(CARD_ROUTE) -> "Task"
    route.startsWith(PROJECT_ROUTE) -> "Project"
    route.startsWith(TASKS_ROUTE) -> "Tasks"
    route.startsWith("search") -> "Search"
    else -> dayOrJob(route, st)
}

private fun dayOrJob(route: String, st: CodexState) = when {
    route.startsWith(PLAN_ROUTE) -> On.Today.title
    route.startsWith(NEED_ROUTE) -> "Today"
    route.startsWith(TASK_ROUTE) -> "Task"
    route.startsWith("slack") -> "Slack"
    else -> jobTitle(route, st)
}

private fun jobTitle(route: String, st: CodexState) =
    st.jobs.firstOrNull { it.key == keyOf(route) && !it.deleted }?.let(::jobName) ?: "Job"

// "wiki:memory", ending in #<id> to open one: the Memory page under More, not a page of the Mordin tab.
internal const val MEMORY_ROUTE = "wiki:memory"

fun isMemoryRoute(route: String) = route.substringBefore('#') == MEMORY_ROUTE

fun claimRoute(f: Row): String = (
    f.str("page_id")?.ifEmpty {
        null
    }?.let { "wiki:${f.profile}:$it" } ?: MEMORY_ROUTE
    ) + "#${f.id}"

internal fun meetingRoutes(push: (String) -> Unit) = MeetingRoutes(
    { push("meeting:${it.key}") },
    { push("meeting:${it.key}#notes") },
    { push("person:$it") },
    { push(ALL_MEETINGS) }
)

@Composable
fun ExtraContent(
    route: String,
    hub: Hub,
    st: CodexState,
    profile: String?,
    now: Long,
    actions: TaskActions,
    ops: CodexOps,
    push: (String) -> Unit,
    pop: () -> Unit,
    onTask: (Row) -> Unit,
) {
    val key = keyOf(route)
    val wikiRoute = route.substringBefore('#')
    val anchor = route.substringAfter('#', "").ifEmpty { null }
    val openMeeting = { m: Row -> push("meeting:${m.key}") }
    val links = FindLinks(push, pop)
    val to = MeetingMoves(
        pop,
        openMeeting,
        { m, part -> push(partRoute(m, part)) },
        { push("person:$it") },
        { push("series:$it") },
        onTask
    )
    val scope = rememberCoroutineScope()
    val openChat: (String) -> Unit = { id ->
        scope.launch {
            if (hub.openSaved(id)) hub.link.value = DeepLink(view = "agents")
        }
    }
    when {
        route.startsWith(FIND_ROUTES) -> {
            val moves = FindMoves(onTask, { push("series:$it") }) { push(claimRoute(it)) }
            FindPages(rememberFindPage(hub, st, profile, now, links), route, st, moves)
        }
        route.startsWith("meeting:") -> {
            val m = st.meetings.firstOrNull { it.key == keyOf(wikiRoute) && !it.deleted }
            if (m == null) {
                GoneMeeting(pop)
            } else {
                MeetingRoute(MeetingCtx(hub, st, m, now, actions, ops, to), route, anchor)
            }
        }
        route.startsWith("series:") ->
            SeriesPage(rememberFindPage(hub, st, null, now, links), st, key, actions.takeUnless { hub.readOnly }, to)
        route == "review" -> ReviewListPage(
            st,
            profile,
            now,
            actions,
            ops.review,
            hub.readOnly,
            ReviewNav(pop, { f -> push(claimRoute(f)) }, openChat)
        )
        route.startsWith("person:") -> PersonPage(
            hub,
            st,
            key,
            now,
            PersonDoes(actions, ops, { push(claimRoute(it)) }) { push("meeting:${it.key}#notes") },
            to
        )
        route == "wiki" -> LibraryPage(hub, st, profile, now, actions, push)
        route.startsWith("wiki:") -> {
            val p = st.pages.firstOrNull { it.key == keyOf(wikiRoute) && !it.deleted }
            if (p == null) {
                Column {
                    PageHeader("Library", onBack = pop)
                    EmptyState("This page is gone", small = false)
                }
            } else {
                WikiPageView(
                    st, p, profile, now, actions, ops.review, { push("review") }, pop, openChat, anchor,
                    onAsk = if (hub.readOnly) {
                        null
                    } else {
                        (
                            { text ->
                                hub.askCodex(
                                    text,
                                    p.profile
                                )
                            }
                            )
                    },
                    readOnly = hub.readOnly, onTask = onTask, onMeeting = openMeeting
                )
            }
        }
        route == "jobs" -> RoutinesPage(
            hub,
            st,
            profile,
            now,
            actions,
            RoutineNav(onTask, { push("job:${it.key}") }, openChat)
        )
        else -> {
            val j = st.jobs.firstOrNull { it.key == key && !it.deleted }
            if (j == null) {
                EmptyState("This routine is gone", small = false)
            } else {
                JobPageView(hub, st, j, now, actions, onTask)
            }
        }
    }
}

// A meeting that is over, or that you said is, has its own page and those behind it. With a summary its notes are one
// of them.
@Composable
private fun MeetingRoute(c: MeetingCtx, route: String, anchor: String?) {
    var ended by rememberSaveable(c.m.key) { mutableStateOf(false) }
    val over = ended || isOver(c.m, c.now)
    val notes = anchor == "notes"
    val part = partOf(route) ?: AfterPart.Notes.takeIf { notes && over && hasSummary(c.m) }
    when {
        isOwnNotes(c.m) -> NotesPage(c)
        part != null -> MeetingPartPage(c, part, saidOf(route))
        over -> AfterPage(c, decidedOf(anchor))
        else -> MeetingPage(c, notes) { ended = true }
    }
}

@Composable
private fun LibraryPage(
    hub: Hub,
    st: CodexState,
    profile: String?,
    now: Long,
    actions: TaskActions,
    push: (String) -> Unit
) {
    val asked by hub.shell.pageAsk.collectAsStateWithLifecycle()
    WikiIndexPage(
        st,
        profile,
        now,
        actions,
        hub.readOnly,
        LibraryNav(
            { push("wiki:${it.key}") },
            { push(claimRoute(it)) },
            { push("review") },
            if (hub.readOnly) null else ({ text -> hub.askCodex(text, proposalProfile(null, profile)) })
        ),
        LibrarySheets(asked) { hub.shell.pageAsk.value = it }
    )
}

@Composable
fun LibraryMenu(hub: Hub, push: (String) -> Unit, close: () -> Unit) {
    val ask = { sheet: PageAsk ->
        {
            close()
            hub.shell.pageAsk.value = sheet
        }
    }
    MenuItem("Notes", "note", ask(PageAsk.Notes))
    if (!hub.readOnly) MenuItem("Ask", "sparkle", ask(PageAsk.AskLibrary))
    MenuItem("Review claims", "checklist", {
        close()
        push("review")
    })
}
