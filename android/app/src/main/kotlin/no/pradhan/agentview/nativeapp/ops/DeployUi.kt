package no.pradhan.agentview.nativeapp.ops

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.Dialog
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.RowTime
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.TabItem
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.menu.DEPLOY_ROUTE
import no.pradhan.agentview.nativeapp.app.pageText
import no.pradhan.agentview.nativeapp.folders.rememberFolder
import no.pradhan.agentview.nativeapp.ui.CodeBlock
import no.pradhan.agentview.nativeapp.ui.FolderHeader
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.LocalAway
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.PageTabs
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.Stage
import no.pradhan.agentview.nativeapp.ui.StageMark
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.ui.select

const val GOING_LIVE = "Going live"

// The changes that show before "Show all".
private const val SHOWN = 12

// Going live: which changes of main customers do not have, one button that sends them after a question, and the places
// with what runs there. A place, by the name of its environment, has a page of its own.
@Composable
fun DeployScreen(hub: Hub, place: String, onBack: () -> Unit) =
    if (place.isEmpty()) LiveScreen(hub, onBack) else PlaceScreen(hub, place, onBack)

@Composable
private fun LiveScreen(hub: Hub, onBack: () -> Unit) {
    val chat by hub.store.state.select { it.shownId }
    var app by rememberSaveable(chat) { mutableStateOf("") }
    val flow = rememberDeployFlow(hub, chat, app)
    var all by rememberSaveable(chat, app) { mutableStateOf(false) }
    val s = flow.status
    TellPage { liveText(s, System.currentTimeMillis()) }
    Column(Modifier.fillMaxSize()) {
        FolderHeader(rememberFolder(hub), onBack) { LiveMenu(flow) }
        if (s != null && s.apps.size > 1) PageTabs(s.apps.map { TabItem(it, it) }, s.app) { app = it }
        Box(Modifier.weight(1f)) {
            PageBody {
                LazyColumn(Modifier.fillMaxSize()) { livePage(flow, s, all) { all = true } }
            }
        }
        LiveFoot(hub, flow)
    }
    DeployQuestion(flow)
}

private fun LazyListScope.livePage(flow: DeployFlow, s: DeployStatus?, all: Boolean, onAll: () -> Unit) {
    item(key = "live") { if (s == null) LargeTitle(GOING_LIVE) else LiveWords(flow, s) }
    deployNews(flow)
    if (s != null) {
        liveRows(s, all, onAll)
        placesRows(flow.hub, s)
        checkRow(s)
    }
    item(key = "end") { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
}

internal class Press(val label: String, val filled: Boolean, val enabled: Boolean, val run: () -> Unit)

// The buttons under a page of Going live.
@Composable
internal fun PressFoot(hub: Hub, presses: List<Press>) {
    if (presses.isEmpty()) return
    FootButtons(hub.shell.snackFloor) {
        presses.forEach { FootButton(it.label, it.run, it.filled, it.enabled) }
    }
}

internal fun askPress(hub: Hub, label: String, ask: String) =
    Press(label, true, !hub.readOnly) { hub.askChat(ask) }

// The one thing to do now. When a deploy failed there are two.
@Composable
private fun LiveFoot(hub: Hub, flow: DeployFlow) {
    val s = flow.status
    val repo = withoutDeployFile(flow.error)
    when {
        s?.broken != null -> PressFoot(hub, listOf(askPress(hub, "Fix with the agent", s.broken.ask)))
        s != null -> PressFoot(hub, livePresses(hub, flow, s))
        repo != null -> FootButtons(hub.shell.snackFloor) {
            SetupButton(hub, "deploy", repo, label = "Let the agent write it")
        }
    }
}

private fun livePresses(hub: Hub, flow: DeployFlow, s: DeployStatus): List<Press> {
    val env = s.liveEnv?.takeIf { it.running == null } ?: return emptyList()
    val failed = env.failed
    val act = s.live?.act?.let { does ->
        val label = if (failed != null && does == LiveAct.DEPLOY) "Deploy again" else s.live.button
        Press(label, failed == null, flow.idle) { flow.act(does) }
    }
    return listOfNotNull(act, failed?.let { askPress(hub, "Fix with the agent", failedAsk(env, it)) })
}

private fun liveText(s: DeployStatus?, now: Long) = pageText(GOING_LIVE, s?.app) {
    if (s == null) return@pageText
    val env = s.liveEnv
    if (env != null) {
        fact("Now", env.running?.title ?: s.live?.title)
        fact("Checks", s.live?.checks?.text)
        list("Not out yet", env.changes.map { it.title })
    }
    list("Places", s.envs.map { "${it.place}: ${runsAt(it, s.envs, s.head.branch, now)}" })
}

@Composable
private fun LiveMenu(flow: DeployFlow) {
    val link = openLink()
    val s = flow.status
    val anyway = s?.takeIf(::canGoAnyway)?.liveEnv
    RoundMore { close ->
        if (anyway != null) {
            MenuItem("Deploy anyway", "rocket", {
                close()
                flow.look(anyway)
            }, enabled = flow.idle)
        }
        MenuItem("Refresh", "refresh", {
            close()
            flow.refresh()
        })
        if (s != null) ServiceItem(s, link, close)
    }
}

@Composable
internal fun ServiceItem(s: DeployStatus, link: (String) -> Unit, close: () -> Unit) {
    if (s.serviceUrl.isEmpty()) return
    MenuItem("Open the deploy service", "link-external", {
        close()
        link(s.serviceUrl)
    })
}

// Why the last press did nothing, and what is wrong with what the page shows or why it shows nothing.
internal fun LazyListScope.deployNews(flow: DeployFlow) {
    val s = flow.status
    flow.refused?.let {
        item(key = "refused") {
            val env = s?.envs?.firstOrNull { e -> e.name == flow.notBack && e.rollbackTo != null }
            val again = { if (env != null) flow.askPutBack(env, System.currentTimeMillis()) }
            PageBanner(it, Status.Warn, "Retry".takeIf { env != null }, again)
        }
    }
    if (s == null) {
        item(key = "problem") { DeployProblem(flow) }
        return
    }
    item(key = "old") {
        val text = when {
            s.asOf != null -> asOfText(s.asOf, System.currentTimeMillis())
            // The line over the page says it when the Mac is away.
            LocalAway.current -> ""
            else -> flow.error
        }
        if (text.isNotEmpty()) PageBanner(text, Status.Warn, "Retry", flow::refresh)
    }
}

@Composable
private fun PageBanner(text: String, status: Status, action: String? = null, onAction: () -> Unit = {}) = Banner(
    text,
    Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
    status = status,
    action = action,
    onAction = onAction
)

@Composable
private fun DeployProblem(flow: DeployFlow) {
    val repo = withoutDeployFile(flow.error)
    if (repo == null) {
        when {
            flow.error.isEmpty() -> Loading("Loading what is not out…", small = false)
            // The line over the page says it when the Mac is away.
            LocalAway.current -> NotLoaded("Could not load what is not out", small = false, onRetry = flow::refresh)
            else -> NotLoaded("${flow.error.trimEnd('.')}.", small = false, onRetry = flow::refresh)
        }
        return
    }
    EmptyState(
        "Not set up yet",
        hint = "A small file says how this project goes out. A session can write it.",
        icon = "rocket",
        small = false
    )
}

// What stands under the title: the steps of what is on its way, why the newest deploy failed, and what waits.
private fun LazyListScope.liveRows(s: DeployStatus, all: Boolean, onAll: () -> Unit) {
    s.broken?.let { b -> item(key = "broken") { LogLines(b.near) } }
    val env = s.liveEnv ?: return
    if (env.running != null) return stepRows(env.running)
    val waits = !isOut(env, s.head.sha) && env.changes.isNotEmpty()
    env.failed?.let {
        failedRows(it)
        if (waits) item(key = "waits") { GroupName(s.live?.title, first = true) }
    }
    if (waits) changeRows(env, all, onAll)
}

// The last lines of a deploy that failed, and the way to the rest.
internal fun LazyListScope.failedRows(f: DeployFailed) {
    if (f.lines.isNotEmpty()) item(key = "lines") { LogLines(deployLog(f)) }
    if (f.url.isNotEmpty()) {
        item(key = "log") {
            val link = openLink()
            ListRow("Open the whole log", leading = { RowIcon("link-external") }, onClick = { link(f.url) })
        }
    }
}

@Composable
internal fun RowIcon(name: String) = TileworkIcon(name, null, Tokens.icon, tint = palette.fgMuted)

@Composable
internal fun ChangeRow(c: DeployChange, now: Long) =
    ListRow(c.title, leading = { RowIcon("git-commit") }, trailing = { RowTime(changeLine(c, now)) })

private fun LazyListScope.changeRows(env: DeployEnv, all: Boolean, onAll: () -> Unit) {
    val now = System.currentTimeMillis()
    val shown = if (all) env.changes else env.changes.take(SHOWN)
    items(shown) { ChangeRow(it, now) }
    if (shown.size < env.changes.size) {
        item { MoreRow("Show ${env.changes.size - shown.size} more", onAll) }
    } else {
        // The server sends the newest ones.
        val older = (env.behind ?: 0) - env.changes.size
        if (older > 0 && env.changes.isNotEmpty()) item { HintLine("And $older older ones") }
    }
}

@Composable
private fun LiveWords(flow: DeployFlow, s: DeployStatus) {
    val now = System.currentTimeMillis()
    val (title, under) = liveTitle(s, now)
    LargeTitle(title)
    (flow.said ?: under)?.let { PageLine(it, Modifier.padding(bottom = Tokens.sp4)) }
}

// What is so now, and the line under it.
private fun liveTitle(s: DeployStatus, now: Long): Pair<String, String?> {
    val (env, live, main) = Triple(s.liveEnv, s.live, s.head.branch)
    return when {
        s.broken != null -> "Nothing can go out" to s.broken.says
        env == null || live == null -> GOING_LIVE to null
        env.running != null -> env.running.title to startedText(env.running, now)
        env.failed != null -> failedHead(env, env.failed, s.envs, main, now)
        isOut(env, s.head.sha) -> live.title to env.deployed?.let { outSince(it.changed, now) }
        live.checks.state == ChecksState.FAILED -> live.title to "${live.checks.text.trimEnd('.')}."
        else -> live.title to customersHave(env, s.envs, main, now)
    }
}

private fun LazyListScope.placesRows(hub: Hub, s: DeployStatus) {
    if (s.envs.isEmpty()) return
    item { GroupName("Places", first = false) }
    items(s.envs, key = { it.name }) { PlaceRow(it, s) { hub.go(Place(DEPLOY_ROUTE, it.name)) } }
}

@Composable
internal fun LogLines(text: String) =
    CodeBlock(text, modifier = Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4), runnable = false)

// The steps of what is on its way to a place.
internal fun LazyListScope.stepRows(r: DeployRunning) = items(r.steps) { step ->
    val mark = when (step.state) {
        StepState.DONE -> Stage.Done
        StepState.RUNNING -> Stage.Half
        StepState.TODO -> Stage.Waiting
    }
    ListRow(step.name, leading = { StageMark(mark, desc = step.state.said) })
}

@Composable
private fun PlaceRow(env: DeployEnv, s: DeployStatus, onOpen: () -> Unit) {
    val going = env.running != null
    val short = if (going) "On its way" else runsShort(env, s.head.branch, System.currentTimeMillis())
    ListRow(
        env.place,
        leading = {
            when {
                going -> StageMark(Stage.Half)
                env.failed != null -> TileworkIcon("mark-failed", "Failed", Tokens.icon, tint = palette.err)
                else -> StageMark(if (env.deployed != null) Stage.Done else Stage.Waiting)
            }
        },
        trailing = { RowTime(short) },
        onClick = onOpen
    )
}

private val CHECK_MARKS = mapOf(
    ChecksState.PASSED to Stage.Done,
    ChecksState.RUNNING to Stage.Half,
    ChecksState.NONE to Stage.Waiting
)

private fun LazyListScope.checkRow(s: DeployStatus) {
    val checks = s.live?.checks?.takeIf { it.text.isNotEmpty() } ?: return
    item(key = "checks") {
        GroupName("Checks", first = false)
        ListRow(checks.text, leading = {
            val mark = CHECK_MARKS[checks.state]
            if (mark != null) StageMark(mark) else TileworkIcon("mark-failed", null, Tokens.icon, tint = palette.err)
        })
    }
}

// The one question before anything is sent. A careful one has Cancel as its filled button.
@Composable
internal fun DeployQuestion(flow: DeployFlow) {
    val a = flow.ask ?: return
    val close = { flow.ask = null }
    if (!a.careful) {
        ConfirmDialog(a.title, a.detail, a.action, a.run, danger = false, onDismiss = close)
        return
    }
    Dialog(a.title, close, detail = a.detail, actions = {
        Button("Cancel", close, variant = ButtonVariant.Filled)
        Button(a.action, {
            close()
            a.run()
        }, variant = ButtonVariant.Danger)
    })
}
