package no.pradhan.agentview.nativeapp.app

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.SaveableStateHolder
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.AppScaffold
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.LocalMenuDot
import io.github.anshuman13.tilework.LocalNotice
import io.github.anshuman13.tilework.SNACK_MS
import io.github.anshuman13.tilework.SnackResult
import io.github.anshuman13.tilework.SnackState
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberShowSnack
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.filterNotNull
import no.pradhan.agentview.nativeapp.app.address.AddressHost
import no.pradhan.agentview.nativeapp.app.away.AwayPage
import no.pradhan.agentview.nativeapp.app.away.MacLine
import no.pradhan.agentview.nativeapp.app.away.rememberAway
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.chatPlace
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.goBack
import no.pradhan.agentview.nativeapp.app.hub.notify
import no.pradhan.agentview.nativeapp.app.hub.openNew
import no.pradhan.agentview.nativeapp.app.hub.startUpdate
import no.pradhan.agentview.nativeapp.app.hub.track
import no.pradhan.agentview.nativeapp.app.menu.AppMenu
import no.pradhan.agentview.nativeapp.app.menu.MEMORY_PAGE
import no.pradhan.agentview.nativeapp.app.menu.RESTART_WAITS
import no.pradhan.agentview.nativeapp.app.menu.STATUS
import no.pradhan.agentview.nativeapp.app.menu.featureOf
import no.pradhan.agentview.nativeapp.app.menu.isListRoute
import no.pradhan.agentview.nativeapp.app.nav.PartBar
import no.pradhan.agentview.nativeapp.app.nav.PartRail
import no.pradhan.agentview.nativeapp.app.share.ShareSheet
import no.pradhan.agentview.nativeapp.app.update.UpdateBanner
import no.pradhan.agentview.nativeapp.chat.ChatScreen
import no.pradhan.agentview.nativeapp.chat.allwork.AllWorkPage
import no.pradhan.agentview.nativeapp.chat.allwork.PiecePage
import no.pradhan.agentview.nativeapp.chat.allwork.SavedChatPage
import no.pradhan.agentview.nativeapp.chat.changes.ChangesPage
import no.pradhan.agentview.nativeapp.chat.design.DesignPage
import no.pradhan.agentview.nativeapp.chat.findings.FindingsPage
import no.pradhan.agentview.nativeapp.chat.start.NewSession
import no.pradhan.agentview.nativeapp.chat.start.StartingChat
import no.pradhan.agentview.nativeapp.chat.transcript.codeColors
import no.pradhan.agentview.nativeapp.chat.voice.VoiceHost
import no.pradhan.agentview.nativeapp.chat.waiting.WaitingPage
import no.pradhan.agentview.nativeapp.chat.work.SpecPage
import no.pradhan.agentview.nativeapp.codex.CodexScreen
import no.pradhan.agentview.nativeapp.codex.listPage
import no.pradhan.agentview.nativeapp.codex.memory.MemoryScreen
import no.pradhan.agentview.nativeapp.codex.overview.StatusHost
import no.pradhan.agentview.nativeapp.codex.rootOf
import no.pradhan.agentview.nativeapp.finance.FinanceScreen
import no.pradhan.agentview.nativeapp.folders.FolderPage
import no.pradhan.agentview.nativeapp.folders.FoldersPage
import no.pradhan.agentview.nativeapp.ops.DeployScreen
import no.pradhan.agentview.nativeapp.ops.McpScreen
import no.pradhan.agentview.nativeapp.ops.UsageScreen
import no.pradhan.agentview.nativeapp.ops.pulls.PullsPage
import no.pradhan.agentview.nativeapp.ops.pulls.PullsScreen
import no.pradhan.agentview.nativeapp.sessions.SessionsScreen
import no.pradhan.agentview.nativeapp.travel.TravelScreen
import no.pradhan.agentview.nativeapp.ui.LocalAway
import no.pradhan.agentview.nativeapp.ui.LocalCodeColors
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.workspace.ChangesScreen
import no.pradhan.agentview.nativeapp.workspace.FilesScreen
import no.pradhan.agentview.nativeapp.workspace.SketchesScreen
import no.pradhan.agentview.nativeapp.workspace.TerminalScreen

private const val MORE = "more/"

internal const val RAIL_MIN_DP = 600

// Material window size class: two panes from 840dp.
private const val EXPANDED_MIN_DP = 840

fun isExpanded(widthDp: Int) = widthDp >= EXPANDED_MIN_DP

@Composable
private fun AppEffects(hub: Hub, snack: SnackState) {
    val notice by hub.notice.collectAsStateWithLifecycle()
    val show = rememberShowSnack(snack)
    LaunchedEffect(notice) {
        notice?.let {
            show(it, null, SNACK_MS)
            hub.notice.compareAndSet(it, null)
        }
    }
    LaunchedEffect(Unit) {
        hub.undoable.collectLatest { u ->
            val action = if (u.undo != null) u.action else null
            if (show(u.text, action, u.ms) == SnackResult.ActionPerformed) u.undo?.invoke()
        }
    }
    LaunchedEffect(Unit) {
        hub.shell.spec.filterNotNull().collect {
            hub.go(Place(SPEC_ROUTE, it.path, it.chat))
            hub.shell.spec.value = null
        }
    }
    UndoQuestion(hub)
    FollowLinks(hub)
}

@Composable
private fun UndoQuestion(hub: Hub) {
    val ask by hub.undoAsk.collectAsStateWithLifecycle()
    ask?.let {
        // Closed first, as what runs may ask again.
        val close = { hub.undoAsk.compareAndSet(it, null) }
        ConfirmDialog(it.title, it.detail, it.action, it.run, danger = false) { close() }
    }
}

@Composable
private fun FollowLinks(hub: Hub) {
    val link by hub.link.collectAsStateWithLifecycle()
    LaunchedEffect(link) {
        val l = link ?: return@LaunchedEffect
        // What it opens would be under the sheet.
        hub.shell.status.value = false
        l.chat?.let(hub::open)
        if (l.page == "sketches") l.slug?.let { hub.sketchSlug.value = it }
        if (l.page == "finance") hub.financeLink.value = l
        l.term?.let { hub.termId.value = it }
        if (l.action == Shortcut.NEW_CHAT) hub.openNew()
        taskOf(l)?.let { hub.shell.openTask.value = it }
        openSheets(hub.shell, l)
        placeFor(l, hub.chatPlace(hub.store.wanted, l.transcript))?.let { to ->
            hub.move { if (l.starts) it.start(to) else it.go(to) }
        }
        hub.link.value = null
    }
}

// The sheets a link opens over the thread.
private fun openSheets(shell: ShellState, l: DeepLink) {
    if (l.view == "brief") shell.openBrief.value = true
    if (l.view == "go") shell.goThrough.value = true
    if (l.action == Shortcut.ADD_TASK) shell.addTask.value = true
}

// A row of the menu.
private fun Hub.openPage(route: String) {
    track(featureOf(route))
    if (route == STATUS) shell.status.value = true else go(Place(route))
}

// What each place of the history keeps.
@Composable
private fun rememberStates(hub: Hub, history: History): SaveableStateHolder {
    val states = rememberSaveableStateHolder()
    val kept = remember { mutableSetOf<String>() }
    LaunchedEffect(history) {
        val keys = history.places.map { it.key }.toSet()
        (kept - keys).forEach(states::removeState)
        kept.clear()
        kept += keys
        hub.shell.pages.keep(keys)
    }
    return states
}

// The shown place. Each keeps its state as long as Back can return to it.
@Composable
private fun ShownPlace(hub: Hub, history: History, twoPane: Boolean, back: () -> Unit, modifier: Modifier) {
    val states = rememberStates(hub, history)
    val starting by hub.fresh.starting.collectAsStateWithLifecycle()
    val writes = history.top.route == NEW_ROUTE
    val sent = starting.takeIf { writes }
    Box(modifier) {
        if (sent != null) return@Box StartingChat(hub, sent, back)
        // A new session is written over the page it was opened on, which TalkBack then does not read.
        Box(if (writes) Modifier.clearAndSetSemantics {} else Modifier) {
            OnePlace(hub, history, if (writes) history.under else history.top, twoPane, states, back)
        }
        if (writes) NewSession(hub, back)
    }
}

@Composable
private fun OnePlace(
    hub: Hub,
    history: History,
    at: Place,
    twoPane: Boolean,
    states: SaveableStateHolder,
    back: () -> Unit
) {
    if (showsChat(at.route, twoPane)) return ChatPanes(hub, history, twoPane, states, back)
    val tell = remember(at.key) { { text: () -> PageText -> hub.shell.pages.tell(at.key, text) } }
    CompositionLocalProvider(LocalTellPage provides tell) {
        states.SaveableStateProvider(at.key) { PlaceScreen(hub, at, back) }
    }
}

// A page of Mordin's rows, which come from his Mac.
internal fun showsMordin(at: Place): Boolean = when {
    at.route == AWAY_ROUTE -> at.id == MORDINS
    at.tab != null -> at.tab?.part == Part.Mordin
    overChat(at.route) || at.route == ORIGIN_ROUTE || at.route == FOLDER_ROUTE -> false
    else -> at.route == MEMORY_PAGE || !at.route.startsWith(MORE)
}

private val OVER_CHAT =
    setOf(
        WORK_ROUTE,
        PIECE_ROUTE,
        CHANGES_ROUTE,
        FINDINGS_ROUTE,
        SAVED_ROUTE,
        SPEC_ROUTE,
        DESIGN_ROUTE,
        WAITING_ROUTE
    )

// A page that belongs to a chat.
@Composable
private fun OverChat(hub: Hub, at: Place, back: () -> Unit) = when (at.route) {
    WORK_ROUTE -> AllWorkPage(hub, at.id, back)
    PIECE_ROUTE -> PiecePage(hub, at.chat, at.id, back)
    CHANGES_ROUTE -> ChangesPage(hub, at.chat, at.id, back)
    FINDINGS_ROUTE -> FindingsPage(hub, at.chat, at.id, back)
    SAVED_ROUTE -> SavedChatPage(hub, at.chat, at.id, back)
    SPEC_ROUTE -> SpecPage(hub, at.id, at.chat, onBack = back)
    DESIGN_ROUTE -> DesignPage(hub, at.id, onBack = back)
    else -> WaitingPage(hub, at.id, back)
}

@Composable
private fun PlaceScreen(hub: Hub, at: Place, back: () -> Unit) {
    val tab = at.tab
    when {
        tab == Tab.Sessions -> Sessions(hub)
        tab == Tab.Pulls -> PullsPage(hub)
        tab == Tab.Folders -> FoldersPage(hub)
        tab != null -> CodexScreen(hub, rootOf(tab))
        isListRoute(at.route) -> CodexScreen(hub, listPage(at.route), onBack = back)
        at.route == FOLDER_ROUTE -> FolderPage(hub, at.id, back)
        at.route in OVER_CHAT -> OverChat(hub, at, back)
        at.route == AWAY_ROUTE -> AwayPage(hub, at, back)
        at.route == ORIGIN_ROUTE -> Column(Modifier.fillMaxSize()) { OriginScreen(hub, onDone = back) }
        at.route.startsWith(MORE) -> {
            val page = at.route.removePrefix(MORE)
            ReadingWidth(page) { MorePage(page, at.id, hub, back) }
        }
        else -> CodexScreen(hub, route = at.route, onBack = back)
    }
}

// A chat opened from a find goes straight to its transcript.
@Composable
private fun Sessions(hub: Hub) = SessionsScreen(
    hub,
    onOpen = { hub.go(hub.chatPlace(hub.store.wanted, transcript = hub.findRequest.value != null)) }
)

@Composable
private fun ReadingWidth(route: String, content: @Composable () -> Unit) {
    if (!cappedRoute(route)) return content()
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        Box(Modifier.widthIn(max = Tokens.pageMax).fillMaxSize()) { content() }
    }
}

@Composable
fun App(hub: Hub) {
    val history by hub.history.collectAsStateWithLifecycle()
    val route = history.top.route
    val width = LocalConfiguration.current.screenWidthDp
    val twoPane = isExpanded(width)
    val back = { hub.goBack(twoPane) }
    // Before the pages, so what is open on one closes first.
    BackHandler(history.canGoBack, back)
    val snack = hub.shell.snack
    val notify = remember(hub) { { text: String -> hub.notify(text) } }
    val connected by hub.connected.collectAsStateWithLifecycle()
    val shared by hub.shared.collectAsStateWithLifecycle()
    AppEffects(hub, snack)
    val mordins = showsMordin(history.top)
    val away = rememberAway(hub, mordins)
    val rail = width >= RAIL_MIN_DP
    LaunchedEffect(route, twoPane) { hub.shell.chatShows.value = showsChat(route, twoPane) }
    val navHidden by hub.shell.navHidden.collectAsStateWithLifecycle()
    val shownId by hub.store.state.select { it.shownId }
    LaunchedEffect(route, shownId) { hub.shell.reading.value = false }
    // A wide window has a chat beside Sessions, which is the place Back returns to.
    LaunchedEffect(route, twoPane, shownId) {
        if (twoPane && route == Tab.Sessions.route && shownId.isNotEmpty()) hub.go(hub.chatPlace(shownId))
    }
    var macs by remember { mutableStateOf(false) }
    val restart by hub.restart.collectAsStateWithLifecycle()

    AppMenu(hub, { macs = true }, hub::openPage) {
        Box(Modifier.fillMaxSize()) {
            AppScaffold(
                snack,
                hub.shell.snackFloor,
                bottomBar = {
                    if (!rail) {
                        AnimatedVisibility(
                            visible = barShown(history.top, navHidden),
                            enter = slideInVertically(tween(Tokens.dur * 2)) { it } +
                                expandVertically(tween(Tokens.dur * 2)),
                            exit = slideOutVertically(tween(Tokens.dur * 2)) { it } +
                                shrinkVertically(tween(Tokens.dur * 2)),
                        ) { Column(Modifier.navigationBarsPadding()) { PartBar(hub, history.part) } }
                    }
                },
            ) { pad ->
                Row(
                    Modifier.fillMaxSize().padding(
                        pad
                    ).consumeWindowInsets(pad).imePadding().windowInsetsPadding(WindowInsets.navigationBars)
                ) {
                    if (rail) PartRail(hub, history.part)
                    Column(Modifier.weight(1f).fillMaxHeight()) {
                        MacLine(hub, history.top, away.what, mordins)
                        if (connected) ShellUpdateBanner(hub)
                        CompositionLocalProvider(
                            LocalNotice provides notify,
                            LocalAway provides away.down,
                            LocalMenuDot provides RESTART_WAITS.takeIf { restart != null },
                            LocalCodeColors provides { t, l -> codeColors(t, l) }
                        ) { ShownPlace(hub, history, twoPane, back, Modifier.weight(1f)) }
                    }
                }
            }
            VoiceHost(hub)
        }
    }

    shared?.let { ShareSheet(hub, it) }
    if (macs) MacSheet(hub) { macs = false }
    StatusHost(hub) { hub.go(Place(it)) }
    AddressHost(hub)
}

// The chat, beside Sessions in a wide window.
@Composable
private fun ChatPanes(hub: Hub, history: History, twoPane: Boolean, states: SaveableStateHolder, back: () -> Unit) {
    val shownId by hub.store.state.select { it.shownId }
    val chat = history.top.takeIf { it.route == CHAT_ROUTE } ?: Place(CHAT_ROUTE, shownId)
    Row(Modifier.fillMaxSize()) {
        if (twoPane) {
            val sessions = history.places.lastOrNull { it.tab == Tab.Sessions } ?: Place(Tab.Sessions.route)
            Box(Modifier.weight(2f).fillMaxHeight()) {
                states.SaveableStateProvider(sessions.key) { Sessions(hub) }
            }
            Box(Modifier.width(Tokens.hairline).fillMaxHeight().background(palette.border))
        }
        Box(Modifier.weight(CHAT_PANE_WEIGHT).fillMaxHeight()) {
            states.SaveableStateProvider(chat.key) { ChatScreen(hub, back.takeIf { !twoPane }) }
        }
    }
}

@Composable
private fun ShellUpdateBanner(hub: Hub) {
    val update by hub.update.collectAsStateWithLifecycle()
    UpdateBanner(update, { hub.startUpdate() })
}

@Composable
private fun MorePage(page: String, id: String, hub: Hub, onBack: () -> Unit) = when (page) {
    "files" -> FilesScreen(hub, onBack, id)
    "changes" -> ChangesScreen(hub, onBack)
    "github" -> PullsScreen(hub, onBack, id.toInt())
    "terminal" -> TerminalScreen(hub, onBack)
    "deploy" -> DeployScreen(hub, id, onBack)
    "mcp" -> McpScreen(hub, onBack)
    "sketches" -> SketchesScreen(hub, id, onBack)
    "travel" -> TravelScreen(hub, onBack)
    "finance" -> FinanceScreen(hub, onBack)
    "memory" -> MemoryScreen(hub, id, onBack)
    "usage" -> UsageScreen(hub, onBack)
    else -> SettingsScreen(hub, onBack, { hub.go(Place(ORIGIN_ROUTE)) }, id)
}

private const val CHAT_PANE_WEIGHT = 3f
