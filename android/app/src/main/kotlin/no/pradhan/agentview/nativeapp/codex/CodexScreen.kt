package no.pradhan.agentview.nativeapp.codex

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.FloatingHeader
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreButton
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.PageTitle
import io.github.anshuman13.tilework.PullToRefresh
import io.github.anshuman13.tilework.SNACK_MS
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.keepScrollInside
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import no.pradhan.agentview.nativeapp.app.CARD_ROUTE
import no.pradhan.agentview.nativeapp.app.DeepLink
import no.pradhan.agentview.nativeapp.app.ExtraContent
import no.pradhan.agentview.nativeapp.app.FIND_CARD
import no.pradhan.agentview.nativeapp.app.LibraryMenu
import no.pradhan.agentview.nativeapp.app.NEW_CARD
import no.pradhan.agentview.nativeapp.app.PROJECT_ROUTE
import no.pradhan.agentview.nativeapp.app.Part
import no.pradhan.agentview.nativeapp.app.TALK_ROUTE
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.away.refusedLine
import no.pradhan.agentview.nativeapp.app.away.useMac
import no.pradhan.agentview.nativeapp.app.codexPlace
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.Undoable
import no.pradhan.agentview.nativeapp.app.hub.askCodex
import no.pradhan.agentview.nativeapp.app.hub.cardDone
import no.pradhan.agentview.nativeapp.app.hub.codexText
import no.pradhan.agentview.nativeapp.app.hub.follow
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.lookAgain
import no.pradhan.agentview.nativeapp.app.hub.searchRecent
import no.pradhan.agentview.nativeapp.app.hub.setCodexFilter
import no.pradhan.agentview.nativeapp.app.hub.setSearchRecent
import no.pradhan.agentview.nativeapp.app.meetingRoutes
import no.pradhan.agentview.nativeapp.app.nav.RootBox
import no.pradhan.agentview.nativeapp.app.nav.RootHeader
import no.pradhan.agentview.nativeapp.app.routeTitle
import no.pradhan.agentview.nativeapp.app.waiting.morningOpened
import no.pradhan.agentview.nativeapp.codex.CodexPage.Board
import no.pradhan.agentview.nativeapp.codex.CodexPage.Extra
import no.pradhan.agentview.nativeapp.codex.CodexPage.Overview
import no.pradhan.agentview.nativeapp.codex.CodexPage.Projects
import no.pradhan.agentview.nativeapp.codex.CodexPage.Tasks
import no.pradhan.agentview.nativeapp.codex.board.BoardActions
import no.pradhan.agentview.nativeapp.codex.board.BoardLinks
import no.pradhan.agentview.nativeapp.codex.board.BoardMenu
import no.pradhan.agentview.nativeapp.codex.board.BoardPage
import no.pradhan.agentview.nativeapp.codex.board.BoardSheets
import no.pradhan.agentview.nativeapp.codex.board.CARD
import no.pradhan.agentview.nativeapp.codex.board.CardLinks
import no.pradhan.agentview.nativeapp.codex.board.CardScreen
import no.pradhan.agentview.nativeapp.codex.board.FindLinks
import no.pradhan.agentview.nativeapp.codex.board.FindPage
import no.pradhan.agentview.nativeapp.codex.board.ProjectActions
import no.pradhan.agentview.nativeapp.codex.board.ProjectLinks
import no.pradhan.agentview.nativeapp.codex.board.ProjectPage
import no.pradhan.agentview.nativeapp.codex.board.ProjectsMenu
import no.pradhan.agentview.nativeapp.codex.board.ProjectsPage
import no.pradhan.agentview.nativeapp.codex.meetings.FIND_ROUTES
import no.pradhan.agentview.nativeapp.codex.meetings.MEETING_PAGES
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingStart
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingsListPage
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingsMenu
import no.pradhan.agentview.nativeapp.codex.meetings.meetings
import no.pradhan.agentview.nativeapp.codex.meetings.newNotes
import no.pradhan.agentview.nativeapp.codex.meetings.noMeetings
import no.pradhan.agentview.nativeapp.codex.overview.AskBar
import no.pradhan.agentview.nativeapp.codex.overview.DAY_ROUTES
import no.pradhan.agentview.nativeapp.codex.overview.DayLinks
import no.pradhan.agentview.nativeapp.codex.overview.DayPages
import no.pradhan.agentview.nativeapp.codex.overview.DayPlanning
import no.pradhan.agentview.nativeapp.codex.overview.GO_THROUGH
import no.pradhan.agentview.nativeapp.codex.overview.GoThroughPage
import no.pradhan.agentview.nativeapp.codex.overview.TODAY_ROUTE
import no.pradhan.agentview.nativeapp.codex.plan.PLAN_ROUTE
import no.pradhan.agentview.nativeapp.codex.plan.PlanLinks
import no.pradhan.agentview.nativeapp.codex.plan.PlanPage
import no.pradhan.agentview.nativeapp.codex.same.SAME_ROUTE
import no.pradhan.agentview.nativeapp.codex.same.SamePage
import no.pradhan.agentview.nativeapp.codex.search.SEARCH_ROUTE
import no.pradhan.agentview.nativeapp.codex.search.SearchLinks
import no.pradhan.agentview.nativeapp.codex.search.SearchMemory
import no.pradhan.agentview.nativeapp.codex.search.SearchPage
import no.pradhan.agentview.nativeapp.codex.search.SearchShow
import no.pradhan.agentview.nativeapp.codex.search.SearchWords
import no.pradhan.agentview.nativeapp.codex.search.foundTask
import no.pradhan.agentview.nativeapp.codex.sheets.EditorSheet
import no.pradhan.agentview.nativeapp.codex.tasks.ALL_FIND
import no.pradhan.agentview.nativeapp.codex.tasks.AddSheet
import no.pradhan.agentview.nativeapp.codex.tasks.OLD_ROUTE
import no.pradhan.agentview.nativeapp.codex.tasks.TASKS_ROUTE
import no.pradhan.agentview.nativeapp.codex.tasks.TaskLinks
import no.pradhan.agentview.nativeapp.codex.tasks.TaskPicks
import no.pradhan.agentview.nativeapp.codex.tasks.TasksPage
import no.pradhan.agentview.nativeapp.codex.tasks.WAITING
import no.pradhan.agentview.nativeapp.codex.tasks.meetingTitles
import no.pradhan.agentview.nativeapp.codex.tasks.noteOf
import no.pradhan.agentview.nativeapp.codex.tasks.routeOf
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.codex.thread.BriefLinks
import no.pradhan.agentview.nativeapp.codex.thread.BriefSheet
import no.pradhan.agentview.nativeapp.codex.thread.CardDoes
import no.pradhan.agentview.nativeapp.codex.thread.CardLog
import no.pradhan.agentview.nativeapp.codex.thread.CardOpens
import no.pradhan.agentview.nativeapp.codex.thread.MordinSays
import no.pradhan.agentview.nativeapp.codex.thread.Opens
import no.pradhan.agentview.nativeapp.codex.thread.RowCardDoes
import no.pradhan.agentview.nativeapp.codex.thread.RowCardSheets
import no.pradhan.agentview.nativeapp.codex.thread.RowSheet
import no.pradhan.agentview.nativeapp.codex.thread.ThreadDoes
import no.pradhan.agentview.nativeapp.codex.thread.ThreadOps
import no.pradhan.agentview.nativeapp.codex.thread.ThreadPage
import no.pradhan.agentview.nativeapp.codex.thread.Trouble
import no.pradhan.agentview.nativeapp.codex.thread.answerCard
import no.pradhan.agentview.nativeapp.codex.thread.answerOther
import no.pradhan.agentview.nativeapp.codex.thread.pickCard
import no.pradhan.agentview.nativeapp.codex.thread.runningQuestion
import no.pradhan.agentview.nativeapp.codex.thread.syncEvery
import no.pradhan.agentview.nativeapp.codex.today.TodayLinks
import no.pradhan.agentview.nativeapp.codex.today.TodayPage
import no.pradhan.agentview.nativeapp.codex.told.TOLD_ROUTE
import no.pradhan.agentview.nativeapp.codex.told.ToldPage
import no.pradhan.agentview.nativeapp.codex.wiki.ReviewOps
import no.pradhan.agentview.nativeapp.net.PrefsKeyValue
import no.pradhan.agentview.nativeapp.ops.CONNECTORS_URL
import no.pradhan.agentview.nativeapp.ui.FootFade
import no.pradhan.agentview.nativeapp.ui.MordinMark
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.openLink

// What a Mordin screen shows and has open: a page, or a route of ExtraRoutes.kt.
private class CodexNav(val page: CodexPage, val route: String?, val push: (String) -> Unit, val pop: () -> Unit) {
    var onRefresh: () -> Unit = {}

    var editKey by mutableStateOf<String?>(null)
    var adding by mutableStateOf(false)

    // The day a new task is for, from the page of a day.
    var addDay by mutableStateOf<Long?>(null)
    var picked by mutableStateOf<Set<String>?>(null)

    val board = BoardSheets()

    val extra get() = route ?: (page as? Extra)?.root

    // The tab it is, null for a page over one.
    val tab get() = tabOf(page).takeIf { route == null }

    // A task or a project you type in has no pull: the scroll to the cursor as the keyboard opens counts as one.
    val typed get() = route?.startsWith(CARD_ROUTE) == true || route?.startsWith(PROJECT_ROUTE) == true

    // A task of the Board has its page there.
    fun openRow(r: Row) = if (r.status == CARD) push(CARD_ROUTE + r.key) else editKey = r.key

    fun add(day: Long? = null) {
        addDay = day
        adding = true
    }

    fun saved() = listOf(editKey.orEmpty(), "$adding", addDay?.toString().orEmpty())

    fun restored(s: List<String>) = apply {
        val next = s.iterator()::next
        editKey = next().ifEmpty { null }
        adding = next().toBoolean()
        addDay = next().toLongOrNull()
    }
}

@Composable
private fun rememberCodexNav(hub: Hub, page: CodexPage, route: String?, onBack: () -> Unit): CodexNav {
    val back by rememberUpdatedState(onBack)
    val new = { CodexNav(page, route, { hub.go(codexPlace(it)) }, { back() }) }
    return rememberSaveable(saver = listSaver({ it.saved() }, { new().restored(it) }), init = new)
}

@Composable
private fun rememberCodexNow(hub: Hub, st: CodexState): Long {
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    val origin by hub.origin.collectAsStateWithLifecycle()
    WhileStarted(origin) {
        while (true) {
            now = System.currentTimeMillis()
            hub.codex.sync()
            waitForSync(hub.codex)
        }
    }
    WhileStarted {
        while (true) {
            delay(MINUTE_MS)
            now = System.currentTimeMillis()
        }
    }
    LaunchedEffect(st) { now = System.currentTimeMillis() }
    return now
}

// A question asked meanwhile ends a long wait.
private suspend fun waitForSync(store: CodexStore) {
    val every = syncEvery(store.state.value.thread)
    withTimeoutOrNull(every) { store.state.first { syncEvery(it.thread) < every } }
}

// One of the tabs of Mordin, a page of the menu such as Library, or a route over them, of the work profile, the
// personal profile or both.
@Composable
fun CodexScreen(hub: Hub, page: CodexPage = Overview, route: String? = null, onBack: () -> Unit = {}) {
    val st by hub.codex.state.collectAsStateWithLifecycle()
    val filterKey by hub.codexFilter.collectAsStateWithLifecycle()
    val profile = filterKey.takeIf { it != "all" }
    val nav = rememberCodexNav(hub, page, route, onBack)
    TellPage { hub.codexText(CodexShown(page, route, nav.editKey)) }
    var refreshing by remember { mutableStateOf(false) }
    val now = rememberCodexNow(hub, st)
    val scope = rememberCoroutineScope()
    val (actions, ops) = remember(hub) { codexOps(hub) }
    val editing = nav.editKey?.let { k -> st.items.firstOrNull { it.key == k && !it.deleted } }
    OpenOnPage(hub, nav, filterKey, gone = editing == null && st.loaded)
    val refresh = {
        scope.launch {
            refreshing = true
            hub.codex.sync()
            refreshing = false
        }
        Unit
    }
    nav.onRefresh = refresh
    val titles = remember(st.meetings) { meetingTitles(st.meetings) }
    CompositionLocalProvider(LocalMeetingTitles provides titles) {
        PageColumn(hub, st, nav, now) {
            PullToRefresh(refreshing, refresh) {
                Box(if (nav.typed) Modifier.keepScrollInside() else Modifier) {
                    CodexBody(hub, st, nav, profile, now, actions, ops)
                    if (nav.tab != null) FootFade()
                }
            }
        }
        CodexSheetsHost(hub, st, nav, profile, now, actions, ops, editing)
    }
}

// The page between its header and its box.
@Composable
private fun PageColumn(hub: Hub, st: CodexState, nav: CodexNav, now: Long, content: @Composable () -> Unit) =
    Box(Modifier.fillMaxSize().background(palette.bg)) {
        val filterKey by hub.codexFilter.collectAsStateWithLifecycle()
        Column(Modifier.align(Alignment.TopCenter).widthIn(max = Tokens.pageMax).fillMaxSize()) {
            Top(hub, st, nav, filterKey, now)
            Box(Modifier.weight(1f)) { content() }
            if (nav.tab != null) RootBox(hub, Part.Mordin)
            if (onThread(nav)) AskBar(hub, st, filterKey.takeIf { it != "all" }, now)
        }
    }

// The header and the line about a sync that was refused, on the pages that do not have their own.
@Composable
private fun Top(hub: Hub, st: CodexState, nav: CodexNav, filterKey: String, now: Long) {
    if (!ownHeader(nav, st)) CodexHeader(hub, st, nav, filterKey.takeIf { it != "all" }, filterKey, now)
    if (!saysItself(nav, st)) RefusedLine(st, now, nav.onRefresh, Modifier.padding(horizontal = Tokens.listPad))
}

private fun codexOps(hub: Hub): Pair<TaskActions, CodexOps> {
    val say = { text: String, undo: (() -> Unit)? -> hub.notify(text, undo) }
    val replies = ReplyOps(hub.api, hub.writes, hub.codex, say, hub.replies.last)
    return TaskActions(hub.codex, say) to CodexOps(PinActions(hub.codex, say), ReviewOps(hub.codex, say), replies)
}

// The Add task sheet a shortcut asks for, and what closes by itself or with Back. gone: the open task is not there.
@Composable
private fun OpenOnPage(hub: Hub, nav: CodexNav, filterKey: String, gone: Boolean) {
    val addRequest by hub.shell.addTask.collectAsStateWithLifecycle()
    LaunchedEffect(addRequest) {
        if (addRequest && onToday(nav)) {
            nav.add()
            hub.shell.addTask.value = false
        }
    }
    val openTask by hub.shell.openTask.collectAsStateWithLifecycle()
    LaunchedEffect(openTask) {
        if (openTask != null && onTasks(nav)) {
            nav.editKey = openTask
            hub.shell.openTask.value = null
        }
    }
    LaunchedEffect(gone, nav.editKey) { if (gone) nav.editKey = null }
    LaunchedEffect(filterKey, nav.route) { nav.picked = null }
    BackHandler(nav.picked != null) { nav.picked = null }
}

@Composable
internal fun RefusedLine(st: CodexState, now: Long, onRetry: () -> Unit, modifier: Modifier = Modifier) {
    if (!st.refused) return
    Banner(refusedLine(st.lastSync, now), modifier, status = Status.Neutral, action = "Retry", onAction = onRetry)
}

private fun onTasks(nav: CodexNav) = nav.route == null && nav.page == Tasks

private val MEETINGS = Extra("meetings")

private fun onMeetings(nav: CodexNav) = nav.route == null && nav.page == MEETINGS

private fun onBoard(nav: CodexNav) = nav.route == null && nav.page == Board

private fun onProjects(nav: CodexNav) = nav.route == null && nav.page == Projects

private fun onToday(nav: CodexNav) = nav.route == null && nav.page == Overview

private fun onThread(nav: CodexNav) = nav.route == TALK_ROUTE

// Tasks, Board, Projects and Meetings say on the page that they load or could not, the pages of today that they load,
// and the conversation that Mordin could not sync.
private fun saysItself(nav: CodexNav, st: CodexState) = when {
    onThread(nav) -> true
    onTasks(nav) || onBoard(nav) || onProjects(nav) -> !st.loaded || neverSynced(st)
    onMeetingPages(nav) -> !st.loaded || noMeetings(st)
    titledBelow(nav) -> !st.loaded
    else -> false
}

@Composable
private fun PageLoading(nav: CodexNav, st: CodexState) = when {
    titledBelow(nav) -> Column(Modifier.fillMaxSize()) {
        PageHeader("", onBack = nav.pop)
        PageTitle(if (nav.route == OLD_ROUTE) WAITING else routeTitle(nav.extra.orEmpty(), st))
        Loading("Loading…", small = false)
    }
    onThread(nav) || onTaskPages(nav) || onMeetingPages(nav) -> Loading("Loading…", small = false)
    else -> Loading("Loading Mordin…")
}

// Go through and the pages that have a name of their own.
private val OWN_HEADER =
    listOf(
        "meeting:", "series:", "person:", "wiki:", CARD_ROUTE, PROJECT_ROUTE, SAME_ROUTE, TOLD_ROUTE, TASKS_ROUTE,
        SEARCH_ROUTE
    )

private fun ownHeader(nav: CodexNav, st: CodexState) = nav.route == GO_THROUGH || titledBelow(nav) ||
    (st.loaded && nav.route != null && OWN_HEADER.any { nav.route.startsWith(it) })

@Composable
private fun CodexHeader(
    hub: Hub,
    st: CodexState,
    nav: CodexNav,
    profile: String?,
    filterKey: String,
    now: Long
) {
    val note = filterKey.takeIf { it != "all" }?.let { profileLabel(it) }
    val tab = nav.tab
    val menu = pageMenu(hub, nav, profile, now)
    when {
        tab != null -> RootHeader(hub, tab, note, menu)
        onThread(nav) -> FloatingHeader(onBack = nav.pop, shown = { 1f }, title = {
            MordinMark()
            Text("Mordin", style = Type.headline, color = palette.fgStrong)
            if (note != null) Text(note, style = Type.meta, color = palette.fgMuted)
        })
        else -> PageHeader(
            routeTitle(nav.extra.orEmpty(), st),
            onBack = nav.pop,
            trailing = note.takeIf { nav.route == null }
        ) {
            pageAdd(hub, nav)?.invoke()
            if (menu != null) MoreButton { close -> menu(close) }
        }
    }
}

private fun pageMenu(
    hub: Hub,
    nav: CodexNav,
    profile: String?,
    now: Long
): (@Composable ColumnScope.(() -> Unit) -> Unit)? = when {
    nav.route != null -> null
    nav.page == Extra("wiki") -> { close -> LibraryMenu(hub, nav.push, close) }
    nav.page == MEETINGS -> { close -> MeetingsMenu(hub, nav.push, { takeNotes(hub, nav, profile, now) }, close) }
    nav.page == Board -> { close ->
        BoardMenu(hub, nav.board, { nav.push(FIND_CARD) }, { newTask(hub, nav) }, close)
    }
    nav.page == Projects -> { close -> ProjectsMenu(hub, nav.board, close) }
    nav.page == Tasks -> { close ->
        MenuItem("Find a task", "search", {
            close()
            nav.push(ALL_FIND)
        })
    }
    else -> null
}

// Opens a new meeting without a time to write in, unless it could not be saved.
private fun takeNotes(hub: Hub, nav: CodexNav, profile: String?, now: Long) {
    val row = newNotes(if (profile == PERSONAL) PERSONAL else WORK, now)
    if (hub.codex.add(row)) nav.push("meeting:${row.key}")
}

// The header's + on the pages that have something to add.
private fun pageAdd(hub: Hub, nav: CodexNav): (@Composable () -> Unit)? {
    val ask = { what: PageAsk -> hub.shell.pageAsk.value = what }
    return when {
        hub.readOnly || nav.route != null -> null
        nav.page == Extra("jobs") -> { { IconBtn("add", "New routine", { ask(PageAsk.NewRoutine) }) } }
        nav.page == Extra("wiki") -> { { LibraryAdd(ask) } }
        else -> null
    }
}

@Composable
private fun LibraryAdd(onAsk: (PageAsk) -> Unit) = MoreButton(label = "Add", icon = "add") { close ->
    MenuItem("New page", "book", {
        close()
        onAsk(PageAsk.NewPage)
    })
    MenuItem("Propose claim", "checklist", {
        close()
        onAsk(PageAsk.ProposeClaim)
    })
}

// Their title stands under the bar.
private fun titledBelow(nav: CodexNav) =
    onDayPages(nav) || nav.route == OLD_ROUTE || nav.route?.startsWith(MEETING_PAGES) == true

// Meetings and the pages that find what was said and decided.
private fun onMeetingPages(nav: CodexNav) = onMeetings(nav) || nav.route?.startsWith(FIND_ROUTES) == true

// All of today and the pages that lead on from it.
private fun onDayPages(nav: CodexNav) = nav.extra?.let { it in DAY_ROUTES || it.startsWith(PLAN_ROUTE) } == true

// The Tasks tab and the pages over it with its lists.
private fun onTaskPages(nav: CodexNav) = nav.extra?.startsWith(TASKS_ROUTE) ?: (nav.page == Tasks)

@Composable
private fun CodexBody(
    hub: Hub,
    st: CodexState,
    nav: CodexNav,
    profile: String?,
    now: Long,
    actions: TaskActions,
    ops: CodexOps
) {
    val extra = nav.extra
    when {
        onBoard(nav) -> BoardScreen(hub, st, nav)
        onProjects(nav) -> ProjectsScreen(hub, st, nav)
        !st.loaded -> PageLoading(nav, st)
        onThread(nav) -> MordinPage(hub, st, nav, profile, now, ops.replies)
        onToday(nav) -> TodayPage(hub, st, profile, now, actions, todayLinks(hub, nav))
        extra == FIND_CARD -> FindScreen(hub, st, nav, profile, now)
        extra?.startsWith(CARD_ROUTE) == true -> CardScreen(hub, st, extra, cardLinks(hub, nav))
        extra?.startsWith(PROJECT_ROUTE) == true -> ProjectScreen(hub, st, extra.removePrefix(PROJECT_ROUTE), nav)
        extra?.startsWith(SEARCH_ROUTE) == true -> SearchScreen(hub, st, nav, profile)
        extra == GO_THROUGH -> GoThroughPage(hub, st, profile, now, ops.replies, nav::openRow, nav.pop)
        onTaskPages(nav) -> TasksScreen(hub, st, nav, profile, now, actions)
        else -> ExtraPage(hub, st, nav, profile, now, actions, ops)
    }
}

@Composable
private fun SearchScreen(hub: Hub, st: CodexState, nav: CodexNav, profile: String?) {
    val words = SearchWords(
        rememberSaveable { mutableStateOf(nav.route.orEmpty().substringAfter('#', "")) },
        rememberSaveable { mutableStateOf("all") }
    )
    var recent by remember { mutableStateOf(hub.searchRecent()) }
    val memory = SearchMemory(recent) { r ->
        recent = r
        hub.setSearchRecent(r)
    }
    val links = SearchLinks(nav::openRow, { nav.push("meeting:${it.key}") }, nav.push)
    SearchPage(hub, st, SearchShow(profile ?: "all", hub::setCodexFilter), words, memory, links, nav.pop)
}

@Composable
private fun TasksScreen(
    hub: Hub,
    st: CodexState,
    nav: CodexNav,
    profile: String?,
    now: Long,
    actions: TaskActions
) {
    val found = { query: String, r: Row -> hub.setSearchRecent(foundTask(hub.searchRecent(), query, r.key)) }
    val picks = TaskPicks(nav.picked) { nav.picked = it }
    // Mordin reads what his Claude account is connected to.
    val browse = openLink()
    TasksPage(st, profile, now, actions, nav.extra, picks, taskLinks(hub, nav, found) { browse(CONNECTORS_URL) })
}

// A card is chosen as one is in the brief, so it is on top in the conversation.
private fun todayLinks(hub: Hub, nav: CodexNav) = TodayLinks(
    nav::openRow,
    { nav.push("meeting:${it.key}") },
    { card ->
        CardLog(PrefsKeyValue(hub.prefs)).chosen = card
        nav.push(TALK_ROUTE)
    },
    { nav.push(TODAY_ROUTE) }
)

private fun opensOf(hub: Hub, nav: CodexNav, browse: (String) -> Unit) = object : CardOpens {
    override fun open(to: Opens) = when (to) {
        is Opens.Task -> nav.openRow(to.row)
        is Opens.Meeting -> nav.push("meeting:${to.row.key}")
        is Opens.Page -> nav.push("wiki:${to.row.key}")
        is Opens.Link -> browse(to.url)
        Opens.Finance -> hub.link.value = DeepLink(page = "finance")
        Opens.Told -> nav.push(TOLD_ROUTE)
    }

    override fun chat(id: String, mac: String?, run: String) {
        hub.openRun.value = (id to run).takeIf { run.isNotEmpty() }
        if (mac != null) hub.useMac(mac)
        if (mac == null) hub.link.value = DeepLink(chat = id) else hub.follow(DeepLink(chat = id))
    }

    override fun page(route: String) = nav.push(route)

    override fun retry() {
        hub.lookAgain()
        nav.onRefresh()
    }
}

// The thread, with what Mordin says now under it and the morning brief over it.
@Composable
private fun MordinPage(
    hub: Hub,
    st: CodexState,
    nav: CodexNav,
    profile: String?,
    now: Long,
    replies: ReplyOps
) {
    // Text in the box changes a draft only while the thread is open.
    val last = hub.replies.last
    DisposableEffect(hub) {
        last.open = true
        onDispose {
            last.open = false
            hub.replies.change.open = null
        }
    }
    val opens = opensOf(hub, nav, openLink())
    var brief by rememberSaveable { mutableStateOf(false) }
    val briefAsked by hub.shell.openBrief.collectAsStateWithLifecycle()
    LaunchedEffect(briefAsked) {
        if (!briefAsked) return@LaunchedEffect
        brief = true
        hub.shell.openBrief.value = false
    }
    val going by hub.shell.goThrough.collectAsStateWithLifecycle()
    LaunchedEffect(going) { if (going) brief = false }
    // The form, result or session a job's or routine's card opened.
    var sheet by rememberSaveable { mutableStateOf<RowSheet?>(null) }
    val ops = remember(hub) { ThreadOps(hub.codex) }
    val say = { said: String, undo: (() -> Unit)? -> hub.notify(said, undo) }
    val rowCards = RowCardDoes(ops, say, { nav.push("job:${it.key}") }) { sheet = it }
    val tasks = remember(hub) { TaskActions(hub.codex, { text, undo -> last.say(text, undo) }) }
    val does = ThreadDoes(
        ops,
        runningQuestion(st.thread, profile, st.reached) != null,
        opens::open,
        { m ->
            ops.undo(m)
            // Its words are in the box again, unless others are.
            if (hub.codexDraft.value.isBlank()) hub.setCodexDraft(m.row.text.orEmpty())
        },
        { q -> hub.askCodex(askIn(st, q.text.orEmpty(), q.profile), q.profile) },
        { brief = true },
        rowCards
    )
    val log = remember(hub) { CardLog(PrefsKeyValue(hub.prefs)) }
    val trouble = remember(hub) { Trouble() }
    val cards = CardDoes(log, opens, tasks, replies, hub::answerCard, hub::pickCard, hub::answerOther)
    ThreadPage(st, profile, now, does) { last -> MordinSays(hub, st, profile, now, last, cards, trouble) }
    sheet?.let { RowCardSheets(hub, st, now, it, rowCards, { to -> sheet = to }, opens::open) }
    if (!brief) return
    val start = { card: String? ->
        brief = false
        log.chosen = card
        hub.morningOpened()
    }
    val today = {
        brief = false
        nav.push(TODAY_ROUTE)
    }
    BriefSheet(hub, st, profile, now, log, BriefLinks(start, today) { brief = false })
}

// The Meetings list, or a page of ExtraRoutes.kt.
@Composable
private fun ExtraPage(
    hub: Hub,
    st: CodexState,
    nav: CodexNav,
    profile: String?,
    now: Long,
    actions: TaskActions,
    ops: CodexOps
) {
    val extra = nav.extra ?: return
    when {
        extra.startsWith(SAME_ROUTE) -> SamePage(hub, st, extra, ops.replies, nav.pop)
        extra.startsWith(TOLD_ROUTE) -> ToldPage(hub, st, profile, extra, nav.push, nav.pop)
        extra in DAY_ROUTES -> {
            val plan = DayPlanning(hub.dayPlan, hub.shell.snackFloor).takeUnless { hub.readOnly }
            val links = DayLinks(nav::openRow, { nav.push("meeting:${it.key}") }, nav.push, nav.pop, plan)
            DayPages(extra, st, profile, now, actions, links)
        }
        extra.startsWith(PLAN_ROUTE) -> {
            val open = { r: Row -> if (r.table == "meetings") nav.push("meeting:${r.key}") else nav.openRow(r) }
            val links = PlanLinks(open, nav.push, nav.pop, hub.shell.snackFloor)
            PlanPage(extra, st, profile, now, hub.dayPlan, actions, links)
        }
        extra == MEETINGS.root -> {
            val start = MeetingStart({ takeNotes(hub, nav, profile, now) }, nav.onRefresh)
            MeetingsListPage(hub, st, profile, now, meetingRoutes(nav.push), start)
        }
        else -> ExtraContent(
            extra,
            hub,
            st,
            profile,
            now,
            actions,
            ops,
            nav.push,
            nav.pop,
            nav::openRow
        )
    }
}

private fun taskLinks(hub: Hub, nav: CodexNav, found: (String, Row) -> Unit, reads: () -> Unit) = TaskLinks(
    nav::openRow,
    { view -> routeOf(view, TODAY_ROUTE)?.let(nav.push) },
    nav.pop,
    { day: Long? -> nav.add(day) }.takeUnless { hub.readOnly },
    reads,
    found,
    nav.onRefresh
)

@Composable
private fun BoardScreen(hub: Hub, st: CodexState, nav: CodexNav) =
    BoardPage(hub, st, nav.board, BoardLinks(nav::openRow, { newTask(hub, nav) }, nav.onRefresh))

private fun cardLinks(hub: Hub, nav: CodexNav) = CardLinks(
    nav.pop,
    onOpen = {
        nav.pop()
        nav.openRow(it)
    },
    onSubtask = nav::openRow,
    onDone = hub::cardDone
)

// The search for a task. One made of its words opens at once, and its Undo closes that page.
@Composable
private fun FindScreen(hub: Hub, st: CodexState, nav: CodexNav, profile: String?, now: Long) {
    val act = remember(hub) { BoardActions(hub.codex, hub::notify) }
    val make = { words: String ->
        val undone = { r: Row -> hub.move { if (it.top.route == CARD_ROUTE + r.key) it.back() else it } }
        act.addFound(words, profile ?: WORK, undone)?.let(nav::openRow)
        Unit
    }
    val links = FindLinks(nav.pop, nav::openRow, make.takeUnless { hub.readOnly }) { nav.push("$SEARCH_ROUTE#$it") }
    FindPage(hub.board.rows(st.items), now, links)
}

@Composable
private fun ProjectsScreen(hub: Hub, st: CodexState, nav: CodexNav) {
    val act = remember(hub) { ProjectActions(hub.codex, hub::notify) }
    ProjectsPage(hub, st, act, nav.board, { nav.push(PROJECT_ROUTE + it) }, nav.onRefresh)
}

@Composable
private fun ProjectScreen(hub: Hub, st: CodexState, name: String, nav: CodexNav) {
    val links = ProjectLinks(
        nav.pop,
        renamed = {
            nav.pop()
            nav.push(PROJECT_ROUTE + it)
        },
        open = { nav.push(CARD_ROUTE + it.key) },
        add = {
            hub.board.new.begin(it)
            hub.board.new.project(it)
            nav.push(NEW_CARD)
        }
    )
    ProjectPage(hub, st, name, links)
}

private fun newTask(hub: Hub, nav: CodexNav) {
    hub.board.new.begin(hub.board.project)
    nav.push(NEW_CARD)
}

@Composable
private fun CodexSheetsHost(
    hub: Hub,
    st: CodexState,
    nav: CodexNav,
    profile: String?,
    now: Long,
    actions: TaskActions,
    ops: CodexOps,
    editing: Row?
) {
    val scope = rememberCoroutineScope()
    val give: (Row) -> Unit = { r ->
        hub.askCodex(taskChatPrompt(r.id, taskTitle(r), noteOf(r.text.orEmpty()), r.sourceUrl), r.profile)
    }
    editing?.let { row ->
        val from = taskMeeting(row, st.meetings)
        EditorSheet(hub, row, now, actions, ops.replies, from, {
            nav.push(
                "meeting:${it.key}"
            )
        }, give, { id ->
            scope.launch {
                if (hub.openSaved(id)) {
                    nav.editKey = null
                    hub.link.value = DeepLink(view = "agents")
                }
            }
        }) { nav.editKey = null }
    }
    if (nav.adding) {
        val day = nav.addDay
        AddSheet(hub, profile, st.meetings, now, day, { nav.adding = false }) {
            hub.undoable.tryEmit(Undoable("Your words are kept", SNACK_MS, { nav.add(day) }, "Go on"))
        }
    }
}
