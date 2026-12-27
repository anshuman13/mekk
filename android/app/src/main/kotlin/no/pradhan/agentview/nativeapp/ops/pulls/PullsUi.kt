package no.pradhan.agentview.nativeapp.ops.pulls

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.PullToRefresh
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.Tab
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.pulls.openPull
import no.pradhan.agentview.nativeapp.app.hub.pulls.pullList
import no.pradhan.agentview.nativeapp.app.menu.SETTINGS_ROUTE
import no.pradhan.agentview.nativeapp.app.nav.RootPage
import no.pradhan.agentview.nativeapp.app.pageText
import no.pradhan.agentview.nativeapp.codex.setup.GITHUB
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.agoShort
import no.pradhan.agentview.nativeapp.ui.isoMillis
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.select

// Pull requests of every project with an open session, with what needs you first and what is over last.
@Composable
internal fun PullsPage(hub: Hub) {
    var fresh by remember { mutableStateOf(false) }
    val shown by hub.store.state.select { st -> st.live.map { it.id } }
    val (load, reload) = rememberLoad(shown) {
        val was = fresh
        fresh = false
        hub.pullList(was)
    }
    val refresh = {
        fresh = true
        reload()
    }
    val all = load.data?.pulls.orEmpty()
    TellPage { pullsText(all) }
    val groups = remember(all) { pullGroups(all) }
    val now = System.currentTimeMillis()
    RootPage(hub, Tab.Pulls) {
        PullToRefresh(load.busy && load.data != null, refresh) {
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
                val error = load.data?.error.orEmpty().ifEmpty { load.error }
                val problem = ghProblem(error)
                when {
                    problem != null -> item { GhProblemState(hub, problem, refresh) }
                    load.data == null -> item { LoadState("the pull requests", load, refresh) }
                    error.isNotEmpty() -> item { Unanswered(error, alone = all.isEmpty(), refresh) }
                    groups.isEmpty() -> item {
                        EmptyState(
                            "Nothing waits for you",
                            icon = "git-pull-request",
                            small = false
                        )
                    }
                }
                if (problem != null) return@LazyColumn
                groups.forEachIndexed { i, (name, prs) ->
                    item(key = "group-$name") { GroupName(name, first = i == 0, inset = Tokens.listPad) }
                    items(prs, key = { "${it.dir}#${it.number}" }) { p -> PrRow(p, now) { hub.openPull(p) } }
                }
            }
        }
    }
}

// GitHub gave nothing, for all projects or for some.
@Composable
private fun Unanswered(why: String, alone: Boolean, onRetry: () -> Unit) {
    if (!alone) return MoreRow("Some could not be loaded, try again", onRetry)
    val away = AWAY.containsMatchIn(why)
    EmptyState(
        if (away) "GitHub does not answer" else "The list could not be loaded",
        hint = if (away) "The list could not be loaded." else why,
        icon = "git-pull-request",
        small = false,
        action = { Button("Try again", onRetry) }
    )
}

private val AWAY = Regex(
    "does not answer|timed out|timeout|error connecting|no such host|connection re|HTTP 5",
    RegexOption.IGNORE_CASE
)

// One pull request of the open session's project.
@Composable
internal fun PullsScreen(hub: Hub, onBack: () -> Unit, number: Int) {
    val chat by hub.store.state.select { it.shownId }
    val (load, reload) = rememberLoad(chat) { hub.pullList(fresh = true) }
    PullScreen(hub, PullAt(chat, number, load.data?.pulls.orEmpty()), onBack, reload)
}

@Composable
private fun GhProblemState(hub: Hub, problem: GhProblem, onRetry: () -> Unit) {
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
                // Settings shows a sign-in that is under way.
                Button("Connect", {
                    hub.setup.signIn(GITHUB)
                    hub.go(Place(SETTINGS_ROUTE, "accounts"))
                }, variant = ButtonVariant.Filled)
            } else {
                Button("Retry", onRetry)
            }
        }
    )
}

// How it stands is one word in red, beside its project and when it changed.
@Composable
private fun PrRow(p: PullRequest, now: Long, onClick: () -> Unit) {
    val ago = "${p.project} \u00b7 ${agoShort(isoMillis(p.updatedAt), now)}"
    val err = palette.err
    val end = buildAnnotatedString {
        p.why?.let {
            withStyle(SpanStyle(color = err)) { append(it.removePrefix("Checks ").replaceFirstChar(Char::uppercase)) }
            append(" \u00b7 ")
        }
        append(ago)
    }
    ListRow(
        if (p.draft) "Draft: ${p.title}" else p.title,
        leading = { PullMark(p.state) },
        trailing = { Text(end, style = Type.subheadline, color = palette.fgQuiet, maxLines = 1) },
        clamp = 2,
        onClick = onClick
    )
}

// The sign of a pull request in the colour of its state.
@Composable
internal fun PullMark(state: String?) = when (state) {
    "MERGED" -> TileworkIcon("git-merge", "Merged", Tokens.icon, tint = palette.primary)
    "CLOSED" -> TileworkIcon("git-pull-request", "Closed", Tokens.icon, tint = palette.err)
    else -> TileworkIcon("git-pull-request", null, Tokens.icon, tint = palette.ok)
}

private fun pullsText(all: List<PullRequest>) = pageText("Pull requests") {
    list("Pull requests", all.map { p -> "${p.project}#${p.number} ${p.title}${p.why?.let { ", $it" }.orEmpty()}" })
}
