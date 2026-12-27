package no.pradhan.agentview.nativeapp.ops.pulls

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.PullToRefresh
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.color
import io.github.anshuman13.tilework.stateLine
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.Tab
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.pulls
import no.pradhan.agentview.nativeapp.app.menu.DEPLOY_ROUTE
import no.pradhan.agentview.nativeapp.app.menu.PULLS_ROUTE
import no.pradhan.agentview.nativeapp.app.nav.RootPage
import no.pradhan.agentview.nativeapp.app.pageText
import no.pradhan.agentview.nativeapp.codex.setup.GITHUB
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.agoShort
import no.pradhan.agentview.nativeapp.ui.isoMillis
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.workspace.StepDoes
import no.pradhan.agentview.nativeapp.workspace.StepWords
import no.pradhan.agentview.nativeapp.workspace.mergedStep

// Pull requests: the open ones of every folder you work in, each in one group.
@Composable
internal fun PullsPage(hub: Hub) {
    var fresh by remember { mutableStateOf(false) }
    val shown by hub.store.state.select { st -> st.live.map { it.id } }
    val (load, reload) = rememberLoad(shown) {
        val was = fresh
        fresh = false
        hub.allPulls(was)
    }
    val refresh = {
        fresh = true
        reload()
    }
    TellPage { pullsText(load.data.orEmpty().flatMap { it.prs }) }
    val groups = remember(load.data) { pullGroups(load.data.orEmpty()).filter { it.second.isNotEmpty() } }
    val now = System.currentTimeMillis()
    RootPage(hub, Tab.Pulls) {
        PullToRefresh(load.busy && load.data != null, refresh) {
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
                val problem = ghProblem(load.error)
                when {
                    problem != null -> item { GhProblemState(hub, problem, refresh) }
                    load.data == null || load.error.isNotEmpty() ->
                        item { LoadState("the pull requests", load, refresh) }
                    groups.isEmpty() -> item { EmptyState("No open pull requests", small = false) }
                }
                if (problem != null) return@LazyColumn
                groups.forEachIndexed { i, (name, prs) ->
                    item(key = "group-$name") { GroupName(name, first = i == 0, inset = Tokens.listPad) }
                    items(prs, key = { "${it.at.folder}#${it.pr.number}" }) { p -> PrRow(p, now) { hub.openPull(p) } }
                }
            }
        }
    }
}

// One pull request of the open chat's folder, and what comes after its merge.
@Composable
internal fun PullsScreen(hub: Hub, onBack: () -> Unit, number: Int) {
    val chat by hub.store.state.select { it.shownId }
    var fresh by remember { mutableStateOf(false) }
    val (load, reload) = rememberLoad(chat) {
        val was = fresh
        fresh = false
        hub.pulls(was)
    }
    val refresh = {
        fresh = true
        reload()
    }
    var open by rememberSaveable(chat) { mutableIntStateOf(number) }
    var merged by rememberSaveable(chat) { mutableStateOf<Merged?>(null) }
    val done = merged
    if (done == null) {
        return PullScreen(hub, chat, open, onBack, onBack, refresh) { acted ->
            merged = acted.base?.let { Merged(open, it, acted.live, acted.removed, acted.folder) }
            refresh()
        }
    }
    TellPage { pageText("Pull request", "#${done.number}") { line("It is merged.") } }
    val next = load.data?.let { prs -> prGroups(prs).flatMap { it.prs } }?.firstOrNull { it.number != done.number }
    val go = next?.let {
        {
            merged = null
            open = it.number
        }
    }
    MergedPage(hub, chat, done, go, onBack, onBack)
}

// A pull request you merged here, and where it went.
private data class Merged(
    val number: Int,
    val base: String,
    val live: Boolean,
    val removed: Boolean,
    val folder: Boolean
) : java.io.Serializable

// What comes after a merge, with the words of Source control. Back is the list.
@Composable
private fun MergedPage(
    hub: Hub,
    chat: String,
    m: Merged,
    onNext: (() -> Unit)?,
    onBack: () -> Unit,
    onClose: () -> Unit
) {
    BackHandler(onBack = onBack)
    Column(Modifier.fillMaxSize()) {
        PageHeader("Pull requests", onBack = onBack)
        StepWords(mergedStep(m.number, m.base, m.live, m.removed, m.folder), { does ->
            when {
                does == StepDoes.LIVE -> hub.go(Place(DEPLOY_ROUTE))
                hub.history.value.top.route == PULLS_ROUTE -> hub.showChat(chat)
                // It stands over the chat already.
                else -> onClose()
            }
        })
        if (onNext != null) ButtonRow { Button("Next pull request", onNext, fill = true) }
    }
}

@Composable
private fun GhProblemState(hub: Hub, problem: GhProblem, onRetry: () -> Unit) {
    val link = openLink()
    val signs = hub.setup.signing
    // The sign-in ended, well or not.
    val retry by rememberUpdatedState(onRetry)
    LaunchedEffect(signs == null) { if (signs == null && problem.signIn) retry() }
    EmptyState(
        problem.title,
        hint = problem.text + problem.cmd?.let { "\n$it" }.orEmpty(),
        small = false,
        action = {
            if (problem.signIn && !hub.readOnly) {
                Button("Connect", { hub.setup.signIn(GITHUB, open = link) }, variant = ButtonVariant.Filled)
            } else {
                Button("Retry", onRetry)
            }
        }
    )
}

@Composable
private fun PrRow(p: PullIn, now: Long, onClick: () -> Unit) {
    val ready = isReady(p.pr)
    ItemRow(
        p.pr.title,
        onClick,
        RowLead.Icon("git-pull-request", ready = ready),
        line = prState(p.pr).takeIf { !ready }?.let { (state, tone) -> stateLine(state, tone.color(), "") },
        time = "${folderName(p.at.folder)} \u00b7 ${agoShort(isoMillis(p.pr.updatedAt), now)}"
    )
}

private fun pullsText(all: List<PullRequest>) = pageText("Pull requests") {
    list("Pull requests", all.map { "#${it.number} ${it.title}" })
}
