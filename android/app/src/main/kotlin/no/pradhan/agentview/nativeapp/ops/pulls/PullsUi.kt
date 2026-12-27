package no.pradhan.agentview.nativeapp.ops.pulls

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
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
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.color
import io.github.anshuman13.tilework.stateLine
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.pulls
import no.pradhan.agentview.nativeapp.app.menu.DEPLOY_ROUTE
import no.pradhan.agentview.nativeapp.app.menu.PULLS_ROUTE
import no.pradhan.agentview.nativeapp.app.pageText
import no.pradhan.agentview.nativeapp.codex.setup.GITHUB
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.agoShort
import no.pradhan.agentview.nativeapp.ui.isoMillis
import no.pradhan.agentview.nativeapp.ui.itemGroup
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.workspace.StepDoes
import no.pradhan.agentview.nativeapp.workspace.StepWords
import no.pradhan.agentview.nativeapp.workspace.mergedStep

// Pull requests: the repo's open ones, each in one group, and the page of one with its review or merge.
@Composable
fun PullsScreen(hub: Hub, onBack: () -> Unit, initial: Int? = null) {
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
    var open by rememberSaveable(chat) { mutableStateOf(initial) }
    val number = open
    var merged by rememberSaveable(chat) { mutableStateOf<Merged?>(null) }
    merged?.let { m ->
        TellPage { pageText("Pull request", "#${m.number}") { line("It is merged.") } }
        val leave = {
            merged = null
            open = null
        }
        val next = load.data?.let { prs -> prGroups(prs).flatMap { it.prs } }?.firstOrNull { it.number != m.number }
        val go = next?.let {
            {
                merged = null
                open = it.number
            }
        }
        MergedPage(hub, chat, m, go, leave, onBack)
        return
    }
    if (number != null) {
        val list = {
            open = null
            refresh()
        }
        PullScreen(hub, chat, number, { if (initial != null) onBack() else list() }, list, refresh) { acted ->
            merged = acted.base?.let { Merged(number, it, acted.live, acted.removed, acted.folder) }
            refresh()
        }
        return
    }
    TellPage { pullsText(load.data.orEmpty()) }
    var all by rememberSaveable(chat) { mutableStateOf(listOf<String>()) }
    val now = System.currentTimeMillis()

    Column(Modifier.fillMaxSize()) {
        PageHeader("Pull requests", onBack = onBack) {
            IconBtn("refresh", "Refresh", refresh, enabled = !load.busy)
        }
        PageBody {
            LazyColumn(Modifier.fillMaxSize()) {
                val problem = ghProblem(load.error)
                val prs = load.data
                when {
                    problem != null -> item { GhProblemState(hub, problem, refresh) }
                    prs == null || load.error.isNotEmpty() -> item { LoadState("the pull requests", load, refresh) }
                    prs.isEmpty() -> item { EmptyState("No open pull requests", small = false) }
                }
                if (problem == null) {
                    prGroups(prs.orEmpty()).forEach { g ->
                        itemGroup(
                            g.title,
                            g.prs,
                            key = { it.number },
                            open = g.title in all,
                            onOpen = { all += g.title },
                            start = Tokens.listPad
                        ) { p -> PrRow(p, now) { open = p.number } }
                    }
                }
                item { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
            }
        }
    }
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
private fun PrRow(pr: PullRequest, now: Long, onClick: () -> Unit) {
    val whose = if (pr.mine) "#${pr.number}" else pr.author
    ItemRow(
        pr.title,
        onClick,
        RowLead.None,
        line = prState(pr)?.let { (state, tone) -> stateLine(state, tone.color(), whose) } ?: whose,
        time = agoShort(isoMillis(pr.updatedAt), now)
    )
}

private fun pullsText(all: List<PullRequest>) = pageText("Pull requests") {
    list("Pull requests", all.map { "#${it.number} ${it.title}" })
}
