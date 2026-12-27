package no.pradhan.agentview.nativeapp.ops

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
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ChoiceRow
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.Dialog
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreButton
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.menu.DEPLOY_ROUTE
import no.pradhan.agentview.nativeapp.app.pageText
import no.pradhan.agentview.nativeapp.ui.CodeBlock
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LocalAway
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.workspace.Chevron
import no.pradhan.agentview.nativeapp.workspace.NamedPress
import no.pradhan.agentview.nativeapp.workspace.StepWords

const val GOING_LIVE = "Going live"

// The changes that show before "Show all".
private const val SHOWN = 5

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
    var picking by remember { mutableStateOf(false) }
    var all by rememberSaveable(chat, app) { mutableStateOf(false) }
    val s = flow.status
    TellPage { liveText(s, System.currentTimeMillis()) }
    Column(Modifier.fillMaxSize()) {
        PageHeader(GOING_LIVE, onBack = onBack) { LiveMenu(flow) }
        PageBody {
            LazyColumn(Modifier.fillMaxSize()) {
                deployNews(hub, flow)
                if (s != null) {
                    if (s.apps.size > 1) item { SettingsRow("App", value = s.app, onClick = { picking = true }) }
                    liveRows(flow, s, all) { all = true }
                    placesRows(hub, s)
                }
                item { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
            }
        }
    }
    if (picking && s != null) AppSheet(s, { app = it }) { picking = false }
    DeployQuestion(flow)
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
    MoreButton { close ->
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
internal fun LazyListScope.deployNews(hub: Hub, flow: DeployFlow) {
    val s = flow.status
    flow.refused?.let { item(key = "refused") { PageBanner(it, Status.Warn) } }
    if (s == null) {
        item(key = "problem") { DeployProblem(hub, flow) }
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
private fun DeployProblem(hub: Hub, flow: DeployFlow) {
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
        "Mekk does not know where $repo runs",
        hint = "A deploy file says which places there are and what may go there.",
        icon = "rocket",
        small = false,
        action = { SetupButton(hub, "deploy", repo, label = "Let the agent write it") }
    )
}

// What customers do not have yet, or what is on its way to them.
private fun LazyListScope.liveRows(flow: DeployFlow, s: DeployStatus, all: Boolean, onAll: () -> Unit) {
    s.broken?.let { brokenRows(flow.hub, it) }
    val env = s.liveEnv ?: return
    if (env.running != null) {
        runningRows(env.running)
    } else {
        failedBanner(flow.hub, s, env)
        val out = isOut(env, s.head.sha)
        item(key = "live") { s.live?.let { LiveWords(flow, it, env, out) } }
        if (!out) changeRows(env, all, onAll)
    }
}

private fun LazyListScope.changeRows(env: DeployEnv, all: Boolean, onAll: () -> Unit) {
    val now = System.currentTimeMillis()
    val shown = if (all) env.changes else env.changes.take(SHOWN)
    items(shown) { ListRow(it.title, changeLine(it, now)) }
    if (shown.size < env.changes.size) {
        item { MoreRow("Show all ${env.changes.size}", onAll) }
    } else {
        // The server sends the newest ones.
        val older = (env.behind ?: 0) - env.changes.size
        if (older > 0 && env.changes.isNotEmpty()) item { HintLine("And $older older ones") }
    }
}

@Composable
private fun LiveWords(flow: DeployFlow, live: DeployLive, env: DeployEnv, out: Boolean) {
    val bad = !out && live.checks.state == ChecksState.FAILED
    val under = when {
        out -> env.deployed?.let { outSince(it.changed, System.currentTimeMillis()) }
        bad -> null
        else -> live.checks.text.ifEmpty { null }
    }
    StepWords(
        live.title,
        flow.said ?: under,
        live.act?.let { NamedPress(live.button) { flow.act(it) } },
        emptyList(),
        enabled = flow.idle,
        more = { if (bad) PageBanner(live.checks.text, Status.Err) }
    )
}

// That the newest deploy failed. Its page has the reason.
private fun LazyListScope.failedBanner(hub: Hub, s: DeployStatus, env: DeployEnv) {
    val f = env.failed ?: return
    item(key = "failed") {
        val text = failedLine(env, f, s.envs, s.head.branch, System.currentTimeMillis())
        PageBanner(text, Status.Err, "See why") { hub.go(Place(DEPLOY_ROUTE, env.name)) }
    }
}

private fun LazyListScope.placesRows(hub: Hub, s: DeployStatus) {
    if (s.envs.isEmpty()) return
    item { SectionHeader("Places") }
    items(s.envs, key = { it.name }) { PlaceRow(it, s) { hub.go(Place(DEPLOY_ROUTE, it.name)) } }
}

// The mistake in the deploy file, over the places as they were before it.
private fun LazyListScope.brokenRows(hub: Hub, b: DeployBroken) = item(key = "broken") {
    Column {
        StepWords(
            "Nothing can go out",
            b.says,
            NamedPress("Fix with the agent") { hub.askChat(b.ask) },
            emptyList(),
            enabled = !hub.readOnly
        )
        LogLines(b.near)
    }
}

@Composable
internal fun LogLines(text: String) =
    CodeBlock(text, modifier = Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4), runnable = false)

// What is on its way to a place, with its steps.
internal fun LazyListScope.runningRows(r: DeployRunning) {
    item(key = "running") { StepWords(r.title, startedText(r, System.currentTimeMillis()), null, emptyList()) }
    items(r.steps) { step ->
        ListRow(
            step.name,
            leading = { TileworkIcon(step.state.icon, step.state.said, Tokens.icon, tint = palette.fgMuted) }
        )
    }
}

@Composable
private fun PlaceRow(env: DeployEnv, s: DeployStatus, onOpen: () -> Unit) = ItemRow(
    env.place,
    onOpen,
    RowLead.None,
    line = runsAt(env, s.envs, s.head.branch, System.currentTimeMillis()),
    trailing = { Chevron() }
)

@Composable
private fun AppSheet(s: DeployStatus, onPick: (String) -> Unit, onDismiss: () -> Unit) =
    Sheet(onDismiss, "App", padded = false, full = false) {
        s.apps.forEach { a ->
            ChoiceRow(a, checked = a == s.app, onClick = {
                onDismiss()
                onPick(a)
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
