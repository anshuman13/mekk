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
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreButton
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.deployBranches
import no.pradhan.agentview.nativeapp.app.pageText
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.Loaded
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.rememberSettled
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.workspace.Chevron
import no.pradhan.agentview.nativeapp.workspace.NamedPress
import no.pradhan.agentview.nativeapp.workspace.StepWords

// The page of one place: what runs there or is on its way, and the branches that can go there.
@Composable
internal fun PlaceScreen(hub: Hub, name: String, onBack: () -> Unit) {
    val chat by hub.store.state.select { it.shownId }
    val app = rememberSaveable(chat, name) { appOf(hub, chat, name) }
    val flow = rememberDeployFlow(hub, chat, app)
    val s = flow.status
    val env = s?.envs?.firstOrNull { it.name == name }
    TellPage { placeText(s, env) }
    Column(Modifier.fillMaxSize()) {
        PageHeader(env?.place ?: GOING_LIVE, onBack = onBack) {
            if (env != null) PlaceMenu(s, env)
        }
        PageBody {
            val finder = if (env != null && takesBranches(s, env)) rememberFinder(hub, chat, s.app) else null
            LazyColumn(Modifier.fillMaxSize()) {
                deployNews(hub, flow)
                if (env != null) {
                    placeRows(flow, s, env, finder)
                } else if (s != null) {
                    item { EmptyState("The deploy file has no such place", small = false) }
                }
                item { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
            }
        }
    }
    DeployQuestion(flow)
}

// The app that Going live showed; after a new start of Mekk the one in the name of the environment.
private fun appOf(hub: Hub, chat: String, name: String): String {
    val kept = hub.deployKept
    return if (kept.chat == chat && kept.status != null) kept.app else name.substringBefore('/', "")
}

private fun placeText(s: DeployStatus?, env: DeployEnv?) = pageText(GOING_LIVE, env?.place) {
    if (s == null || env == null) return@pageText
    val (title, under) = placeHead(env, s.envs, s.head.branch, System.currentTimeMillis())
    fact("Open place", env.running?.title ?: title)
    fact("About it", under)
    val f = env.failed ?: return@pageText
    val (failed, why) = failedHead(env, f, s.envs, s.head.branch, System.currentTimeMillis())
    fact("Newest deploy", "$failed. $why")
}

// Whether another branch can go there now.
private fun takesBranches(s: DeployStatus, env: DeployEnv) =
    !s.stuck && env.running == null && !takesOnlyMain(env)

private fun LazyListScope.placeRows(flow: DeployFlow, s: DeployStatus, env: DeployEnv, finder: Finder?) {
    if (env.running != null) {
        runningRows(env.running)
        return
    }
    item(key = "place") { PlaceWords(flow, s, env) }
    val now = System.currentTimeMillis()
    val failed = env.failed
    if (failed != null) {
        if (failed.lines.isNotEmpty()) item(key = "lines") { LogLines(deployLog(failed)) }
    } else {
        items(env.taken?.changes.orEmpty()) { ListRow(it.title, changeLine(it, now)) }
    }
    if (firstVersion(s, env)) {
        item(key = "first") { HintLine("There is no earlier version to put back.") }
    }
    finder?.let { branchRows(flow, env, it) }
}

@Composable
private fun PlaceMenu(s: DeployStatus, env: DeployEnv) {
    val link = openLink()
    val log = env.failed?.url.orEmpty()
    if (log.isEmpty() && s.serviceUrl.isEmpty()) return
    MoreButton { close ->
        if (log.isNotEmpty()) {
            MenuItem("Open the log", "output", {
                close()
                link(log)
            })
        }
        ServiceItem(s, link, close)
    }
}

private fun placeTitle(s: DeployStatus, env: DeployEnv, now: Long): Pair<String, String> {
    val main = s.head.branch
    env.failed?.let { return failedHead(env, it, s.envs, main, now) }
    val (title, under) = placeHead(env, s.envs, main, now)
    return title to (env.taken?.let { takenText(it, now) } ?: under)
}

@Composable
private fun PlaceWords(flow: DeployFlow, s: DeployStatus, env: DeployEnv) {
    val link = openLink()
    val now = System.currentTimeMillis()
    val (title, under) = placeTitle(s, env, now)
    // Production gets it from the first page, with what goes out and how its checks went.
    val sends = !env.production && env.defaultBranchOnly && !s.stuck && !isOut(env, s.head.sha)
    val opens = env.address.isNotEmpty() && env.deployed != null
    val back = putBackLabel(env, now).takeIf { !s.stuck }
    // Without a reason the log is all there is to go by.
    val log = env.failed?.takeIf(::noReason)?.url.orEmpty()
    val main = when {
        sends -> NamedPress("Deploy to ${env.words}") { flow.look(env) }
        log.isNotEmpty() -> NamedPress("Open the log") { link(log) }
        else -> null
    }
    StepWords(
        title,
        flow.said ?: under.ifEmpty { null },
        main,
        listOfNotNull(
            if (opens) NamedPress("Open ${env.words}", "link-external") { link(env.address) } else null,
            back?.let { NamedPress(it, "history") { flow.askPutBack(env, System.currentTimeMillis()) } }
        ),
        enabled = flow.idle
    )
}

// The branches that can go out, for the words in the field.
private class Finder(
    val words: String,
    val onWords: (String) -> Unit,
    val found: Loaded<List<DeployBranch>>,
    val onRetry: () -> Unit
)

@Composable
private fun rememberFinder(hub: Hub, chat: String, app: String): Finder {
    var words by rememberSaveable { mutableStateOf("") }
    val asked = rememberSettled(words.trim())
    val (found, retry) = rememberLoad(chat, app, asked) { hub.deployBranches(app, asked) }
    return remember(words, found) { Finder(words, { words = it }, found, retry) }
}

private fun LazyListScope.branchRows(flow: DeployFlow, env: DeployEnv, f: Finder) {
    item(key = "branches") {
        Column {
            SectionHeader(if (env.deployed != null) "Send another branch" else "Send a branch")
            SearchField(f.words, f.onWords, "Find a branch or paste a commit")
        }
    }
    val rows = f.found.data
    when {
        rows == null && f.found.error.isEmpty() -> item(key = "finding") { Loading("Loading the branches…") }
        rows == null -> item(key = "unfound") {
            NotLoaded("Could not load the branches", raw = f.found.error, onRetry = f.onRetry)
        }
        rows.isEmpty() -> item(key = "none") {
            EmptyState("No branch with that name", hint = "Only branches on GitHub can go out.", icon = "git-branch")
        }
        else -> items(rows, key = { "branch-${it.ref}" }) { b ->
            ItemRow(
                b.title,
                { flow.look(env, b.ref) },
                RowLead.None,
                line = changedText(b.at, System.currentTimeMillis()),
                trailing = { Chevron() }
            )
        }
    }
}
