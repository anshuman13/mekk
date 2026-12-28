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
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.RowTime
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.deployBranches
import no.pradhan.agentview.nativeapp.app.pageText
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.Loaded
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.Stage
import no.pradhan.agentview.nativeapp.ui.StageMark
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.rememberSettled
import no.pradhan.agentview.nativeapp.ui.select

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
        WhereHeader("rocket", GOING_LIVE, onBack) { if (env != null) PlaceMenu(s, env) }
        Box(Modifier.weight(1f)) {
            PageBody {
                val finder = if (env != null && takesBranches(s, env)) rememberFinder(hub, chat, s.app) else null
                LazyColumn(Modifier.fillMaxSize()) { placePage(flow, s, env, finder) }
            }
        }
        if (env != null && env.running == null) PressFoot(hub, placePresses(flow, s, env, openLink()))
    }
    DeployQuestion(flow)
}

private fun LazyListScope.placePage(flow: DeployFlow, s: DeployStatus?, env: DeployEnv?, finder: Finder?) {
    if (s != null && env != null) item(key = "place") { PlaceWords(flow, s, env) }
    deployNews(flow)
    if (s != null && env != null) {
        placeRows(flow, s, env, finder)
    } else if (s != null) {
        item(key = "gone") { EmptyState("The deploy file has no such place", small = false) }
    }
    item(key = "end") { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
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
    if (env.running != null) return stepRows(env.running)
    val now = System.currentTimeMillis()
    val taken = env.taken?.changes.orEmpty()
    if (env.failed != null) {
        failedRows(env.failed)
    } else if (taken.isNotEmpty()) {
        item(key = "taken") { GroupName("Taken back", first = true) }
        items(taken) { ChangeRow(it, now) }
    }
    finder?.let { branchRows(flow, env, it) }
    val versions = versionsAt(env, s.head.branch, now)
    if (versions.isNotEmpty()) item(key = "versions") { GroupName("Versions", first = false) }
    items(versions, key = { "version-${it.sha}" }) { v ->
        val back = { flow.askPutBack(env, System.currentTimeMillis()) }
        VersionRow(v, back.takeIf { v.back && !s.stuck && flow.idle && env.taken != null })
    }
    if (firstVersion(s, env)) {
        item(key = "first") { HintLine("There is no earlier version to put back.") }
    }
}

@Composable
private fun VersionRow(v: DeployVersionRow, onBack: (() -> Unit)?) = ListRow(
    v.at,
    leading = { if (v.now) StageMark(Stage.Done, desc = "Runs there now") else RowIcon("history") },
    trailing = {
        RowTime(v.by)
        if (onBack != null) Button("Put back", onBack, size = ButtonSize.Sm)
    }
)

@Composable
private fun PlaceMenu(s: DeployStatus, env: DeployEnv) {
    val link = openLink()
    val log = env.failed?.url.orEmpty()
    if (log.isEmpty() && s.serviceUrl.isEmpty()) return
    RoundMore { close ->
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
    val now = System.currentTimeMillis()
    val (title, under) = env.running?.let { it.title to startedText(it, now) } ?: placeTitle(s, env, now)
    PageLine(env.place)
    LargeTitle(title)
    (flow.said ?: under.ifEmpty { null })?.let { PageLine(it, Modifier.padding(bottom = Tokens.sp4)) }
}

// What can be done with the place. Nothing goes there without the question that follows.
private fun placePresses(flow: DeployFlow, s: DeployStatus, env: DeployEnv, link: (String) -> Unit) = buildList {
    if (env.address.isNotEmpty() && env.deployed != null) {
        add(Press("Open ${env.words}", false, true) { link(env.address) })
    }
    if (!s.stuck) sendPress(flow, s, env)?.let(::add)
    if (env.taken != null) add(askPress(flow.hub, "Find the cause", takenAsk(env, env.taken)))
    // After a version was put back the one before that is in its row.
    val back = putBackLabel(env, System.currentTimeMillis()).takeIf { !s.stuck && env.taken == null }
    if (back != null) add(Press(back, false, flow.idle) { flow.askPutBack(env, System.currentTimeMillis()) })
}

// Production gets it from the first page, with what goes out and how its checks went.
private fun sendPress(flow: DeployFlow, s: DeployStatus, env: DeployEnv) = when {
    env.taken != null -> Press("Send them again", false, flow.idle) { flow.look(env) }
    env.production || !env.defaultBranchOnly || isOut(env, s.head.sha) -> null
    else -> Press("Deploy to ${env.words}", true, flow.idle) { flow.look(env) }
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
            GroupName(if (env.deployed != null) "Send another branch" else "Send a branch", first = true)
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
                RowLead.Icon("git-branch"),
                time = changedText(b.at, System.currentTimeMillis())
            )
        }
    }
}
