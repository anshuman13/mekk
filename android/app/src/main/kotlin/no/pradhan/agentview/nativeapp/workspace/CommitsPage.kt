package no.pradhan.agentview.nativeapp.workspace

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.ChoiceRow
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.PropChip
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.branches
import no.pradhan.agentview.nativeapp.app.hub.graph
import no.pradhan.agentview.nativeapp.app.hub.searchCommits
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.folders.rememberFolder
import no.pradhan.agentview.nativeapp.ops.pulls.close
import no.pradhan.agentview.nativeapp.ui.Big
import no.pradhan.agentview.nativeapp.ui.ChipLine
import no.pradhan.agentview.nativeapp.ui.FolderHeader
import no.pradhan.agentview.nativeapp.ui.FootRow
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.Loaded
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.agoShort
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.rememberSettled
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.workspace.changes.CommitView
import no.pradhan.agentview.nativeapp.workspace.changes.CompareChoice
import no.pradhan.agentview.nativeapp.workspace.changes.ComparePage
import no.pradhan.agentview.nativeapp.workspace.changes.GraphPage
import no.pradhan.agentview.nativeapp.workspace.changes.commitDays

private const val PAGE = 200

// What the page of the commits shows: the branch, how many, and the commit, search or comparison that is open.
private class CommitsPlace(
    val all: MutableState<Boolean>,
    val many: MutableState<Int>,
    val open: MutableState<String?>,
    val compares: MutableState<Boolean>,
    // The words of the search, or null while its field does not show.
    val words: MutableState<String?>
)

@Composable
private fun rememberCommitsPlace(chat: String, first: String?) = CommitsPlace(
    rememberSaveable(chat) { mutableStateOf(false) },
    rememberSaveable(chat) { mutableStateOf(PAGE) },
    rememberSaveable(chat, first) { mutableStateOf(first) },
    rememberSaveable(chat) { mutableStateOf(false) },
    rememberSaveable(chat) { mutableStateOf<String?>(null) }
)

// The commits of the branch or of all branches, by day. `first` is the one to open at once.
@Composable
internal fun CommitsPage(c: Committing, first: String?, onBack: () -> Unit) {
    val hub = c.hub
    val cwd by hub.store.state.select { st -> shownCwd(st).orEmpty() }
    val choice = remember(cwd) { CompareChoice(hub.prefs, cwd) }
    val place = rememberCommitsPlace(c.chat, first)
    var bases by remember { mutableStateOf(false) }
    val list = rememberLazyListState()
    val (load, reload) = rememberLoad(c.chat, place.all.value, place.many.value, c.next.unpushed) {
        hub.graph(place.many.value, place.all.value)
    }
    if (bases) BaseSheet(hub, choice, { bases = false }) { place.compares.value = true }
    val open = place.open.value
    when {
        // Opened from the list of Changes, Back leads there.
        open != null -> CommitView(hub, open, load.data?.origin, choice) {
            if (open == first) onBack() else place.open.value = null
        }
        place.compares.value -> ComparePage(hub, choice, { bases = true }) { place.compares.value = false }
        else -> {
            val back = { if (place.words.value != null) place.words.value = null else onBack() }
            BackHandler(onBack = back)
            Column(Modifier.fillMaxSize()) {
                CommitsHead(c, place, back) { bases = true }
                PageBody(Modifier.weight(1f)) { Listed(hub, place, load, reload, list) }
                if (place.words.value == null) PushFoot(c, onBack)
            }
        }
    }
}

@Composable
private fun CommitsHead(c: Committing, place: CommitsPlace, onBack: () -> Unit, onCompare: () -> Unit) = Column {
    val words = place.words.value
    FolderHeader(rememberFolder(c.hub), onBack) {
        if (words == null) RoundAction("search", "Search commits", { place.words.value = "" })
        RoundMore { close ->
            MenuItem("Compare with\u2026", "git-compare", {
                close()
                onCompare()
            })
        }
    }
    if (words == null) {
        LargeTitle("Commits")
        BranchLine(c.status, place.all.value) { place.all.value = it }
    } else {
        SearchField(words, { place.words.value = it }, "Words, author:, file: or sha:", focus = true)
    }
}

// What was found, or the list while nothing is asked.
@Composable
private fun Listed(hub: Hub, place: CommitsPlace, load: Loaded<GraphPage>, onRetry: () -> Unit, list: LazyListState) {
    val asked = rememberSettled(place.words.value.orEmpty().trim())
    val (found, retry) = rememberLoad(asked) { if (asked.isEmpty()) null else hub.searchCommits(asked) }
    val open = { hash: String -> place.open.value = hash }
    if (asked.isEmpty() || place.words.value == null) {
        CommitList(load.data, list, "No commits yet", open, { place.many.value += PAGE }) {
            LoadState("the commits", load, onRetry)
        }
    } else {
        val page = found.data?.copy(local = load.data?.local.orEmpty(), more = false)
        CommitList(page, rememberLazyListState(), "No commits found", open, {}) {
            LoadState("the commits", found, retry)
        }
    }
}

@Composable
private fun PushFoot(c: Committing, onPush: () -> Unit) {
    val n = c.next.unpushed
    val can = n > 0 && c.next.remote && c.running == null
    if (!can || c.hub.readOnly) return
    FootRow {
        // Changes shows how the push goes.
        Big("Push ${if (n == 1) "1 commit" else "$n commits"}", {
            c.act(StepDoes.PUSH)
            onPush()
        }, on = c.idle)
    }
}

@Composable
private fun CommitList(
    page: GraphPage?,
    list: LazyListState,
    none: String,
    onOpen: (String) -> Unit,
    onMore: () -> Unit,
    state: @Composable () -> Unit
) = Box {
    val now = System.currentTimeMillis()
    val days = remember(page) { page?.let { commitDays(it, now) }.orEmpty() }
    LazyColumn(Modifier.fillMaxSize(), list) {
        item { state() }
        days.forEachIndexed { i, (day, commits) ->
            item(key = "day $day") { GroupName(day, first = i == 0) }
            items(commits, key = { it.hash }) { c ->
                val at = if (now - c.at < HOUR_MS) agoShort(c.at, now) else clock(c.at)
                CommitRow(c.subject, at) { onOpen(c.hash) }
            }
        }
        if (page?.more == true) item { MoreRow("Show more", onMore, start = Tokens.headPad) }
        item { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
    }
    if (page != null && days.isEmpty()) EmptyState(none, icon = "git-commit", small = false)
}

private const val HOUR_MS = 3_600_000L

@Composable
internal fun CommitRow(subject: String, time: String, onOpen: () -> Unit) = ListRow(
    subject,
    leading = { TileworkIcon("git-commit", null, Tokens.icon, tint = palette.fgMuted) },
    trailing = { Text(time, style = Type.subheadline, color = palette.fgQuiet) },
    clamp = 2,
    onClick = onOpen
)

// The branch whose commits show, with how far it is ahead or behind.
@Composable
private fun BranchLine(s: GitStatus, all: Boolean, onAll: (Boolean) -> Unit) = Box {
    var open by remember { mutableStateOf(false) }
    val branch = s.branch.ifEmpty { "No branch" }
    ChipLine(label = "Pick a branch", onOpen = { open = true }) {
        PropChip(if (all) "All branches" else branch, icon = "git-branch")
        if (!all && s.behind > 0) PropChip("${s.behind} behind", icon = "arrow-down")
    }
    Menu(open, { open = false }, round = true) {
        listOf(false to branch, true to "All branches").forEach { (value, label) ->
            MenuItem(label, "", {
                open = false
                onAll(value)
            }, checked = all == value)
        }
    }
}

@Composable
private fun BaseSheet(hub: Hub, choice: CompareChoice, onDismiss: () -> Unit, onPick: () -> Unit) =
    Sheet(onDismiss, "Compare with", padded = false, full = false) {
        val (load, reload) = rememberLoad(Unit) { hub.branches() }
        LoadState("the branches", load, reload)
        val list = load.data ?: return@Sheet
        if (list.branches.isEmpty()) HintLine("No other branches")
        list.branches.forEach { b ->
            ChoiceRow(b, if (b == list.base) "Default" else null, checked = b == (choice.base ?: list.base), onClick = {
                onDismiss()
                choice.compareWith(b.takeIf { it != list.base })
                onPick()
            })
        }
    }
