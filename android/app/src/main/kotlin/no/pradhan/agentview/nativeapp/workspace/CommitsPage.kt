package no.pradhan.agentview.nativeapp.workspace

import android.content.SharedPreferences
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.ChoiceRow
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreButton
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Tokens
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.branchDiff
import no.pradhan.agentview.nativeapp.app.hub.branches
import no.pradhan.agentview.nativeapp.app.hub.commitDiff
import no.pradhan.agentview.nativeapp.codex.autopilot.GitCommit
import no.pradhan.agentview.nativeapp.sessions.metaLine
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.Loaded
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.agoShort
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.ui.shownRows

// What the page keeps on this phone: the branch it compares with, and how it shows a diff.
private class CompareChoice(private val prefs: SharedPreferences, private val cwd: String) {
    private val baseState = mutableStateOf(prefs.getString(compareBaseKey(cwd), null))
    private val hideWsState = mutableStateOf(prefs.getBoolean(HIDE_WS_KEY, false))
    private val scopeState = mutableStateOf(prefs.getString(SCOPE_KEY, null))

    val base get() = baseState.value
    val hideWs get() = hideWsState.value
    val scope get() = scopeState.value

    // The section stays with nothing in it while a choice made there may be why.
    val isSet get() = base != null || scope != null

    fun compareWith(branch: String?) {
        prefs.edit().putString(compareBaseKey(cwd), branch).apply()
        baseState.value = branch
    }

    fun toggleWs() {
        hideWsState.value = !hideWs
        prefs.edit().putBoolean(HIDE_WS_KEY, hideWs).apply()
    }

    fun toggleUncommitted() {
        scopeState.value = if (scope == UNCOMMITTED) null else UNCOMMITTED
        prefs.edit().putString(SCOPE_KEY, scope).apply()
    }
}

// The commits of the branch and their files, or those of `first` only.
@Composable
fun CommitsPage(
    hub: Hub,
    status: GitStatus,
    first: String?,
    onBack: () -> Unit,
    modifier: Modifier = Modifier
) {
    BackHandler(onBack = onBack)
    val chat by hub.store.state.select { it.shownId }
    val cwd by hub.store.state.select { st -> shownCwd(st).orEmpty() }
    val choice = remember(cwd) { CompareChoice(hub.prefs, cwd) }
    val (branch, reload) = rememberLoad(chat, choice.base, choice.hideWs, choice.scope) {
        hub.branchDiff(choice.base, choice.hideWs, choice.scope)
    }
    val since = rememberCommitted(hub, branch, status.branch, choice, first)
    Column(modifier.fillMaxSize()) {
        PageHeader("Commits", onBack = onBack)
        PageBody {
            LazyColumn(Modifier.fillMaxSize()) {
                item { HintLine(placeLine(cwd, status)) }
                item { LoadState("the commits", branch, reload) }
                if (since != null) committedSection(since)
                if (since == null && branch.data != null) item { EmptyState("No commits", small = false) }
                item { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
            }
        }
    }
}

private fun placeLine(cwd: String, s: GitStatus) = metaLine(
    cwd.substringAfterLast('/'),
    s.branch.ifEmpty { "No branch" },
    if (s.behind > 0) "${s.behind} behind" else null,
    if (s.ahead > 0) "${s.ahead} ahead" else null
)

// Which commit is picked, and which rows of the section are open.
private class CommittedOpen(
    val picked: MutableState<String?>,
    val patches: MutableState<List<String>>,
    val more: MutableState<List<String>>
)

// The picked commit's files as they load, and the shown diff split by file.
private class CommittedLoad(val state: Loaded<BranchDiff?>, val diffs: Map<String, String>?, val onRetry: () -> Unit)

// The section of the branch's commits: what it compares, and the files of the picked commit or of all.
private class Committed(
    val branch: BranchDiff,
    val current: String?,
    val choice: CompareChoice,
    val rows: CommittedOpen,
    val load: CommittedLoad,
    val onBases: () -> Unit
) {
    private val picked = rows.picked
    val patches = rows.patches
    val open = rows.more

    // The branch has short hashes, and the page may be opened with a whole one.
    val pick = picked.value?.let { h -> branch.commits.firstOrNull { h.startsWith(it.hash) }?.hash }

    // The files of the picked commit, or of the whole branch.
    val shown = if (pick == null) branch else load.state.data
    val allOpen = shown?.files.orEmpty().let { f -> f.isNotEmpty() && f.all { it.path in patches.value } }

    fun pickCommit(hash: String?) {
        picked.value = hash
        patches.value = emptyList()
        open.value -= FILES
    }

    fun toggleAll() {
        patches.value = if (allOpen) emptyList() else shown?.files.orEmpty().map { it.path }
        open.value = if (allOpen) open.value - FILES else open.value + FILES
    }

    companion object {
        const val FILES = "files"
        const val COMMITS = "commits"
    }
}

@Composable
private fun rememberCommitted(
    hub: Hub,
    load: Loaded<BranchDiff>,
    current: String?,
    choice: CompareChoice,
    first: String?
): Committed? {
    val chat by hub.store.state.select { it.shownId }
    val picked = rememberSaveable(chat, first) { mutableStateOf(first) }
    val rows = CommittedOpen(
        picked,
        rememberSaveable(chat) { mutableStateOf(listOf<String>()) },
        rememberSaveable(chat) { mutableStateOf(listOf<String>()) }
    )
    val (commit, retry) = rememberLoad(chat, picked.value, choice.hideWs) {
        picked.value?.let { hub.commitDiff(it, choice.hideWs) }
    }
    var bases by remember { mutableStateOf<BranchList?>(null) }
    val scope = rememberCoroutineScope()
    val branch = load.data
    bases?.let { list ->
        BaseSheet(list, branch?.base, { bases = null }) { choice.compareWith(it.takeIf { b -> b != list.base }) }
    }
    val diffs = rememberDiffs(if (picked.value == null) branch?.diff else commit.data?.diff)
    if (branch == null || (branch.files.isEmpty() && !choice.isSet)) return null
    return Committed(branch, current, choice, rows, CommittedLoad(commit, diffs, retry)) {
        scope.launch { bases = runCatching { hub.branches() }.getOrElse { BranchList() } }
    }
}

@Composable
private fun BaseSheet(list: BranchList, current: String?, onDismiss: () -> Unit, onPick: (String) -> Unit) =
    Sheet(onDismiss, "Compare against", padded = false, full = false) {
        if (list.branches.isEmpty()) HintLine("No other branches")
        list.branches.forEach { b ->
            ChoiceRow(b, if (b == list.base) "Default" else null, checked = b == current, onClick = {
                onDismiss()
                onPick(b)
            })
        }
    }

private fun LazyListScope.committedSection(s: Committed) {
    val b = s.branch
    item {
        Row(Modifier.padding(end = Tokens.sp2), verticalAlignment = Alignment.CenterVertically) {
            SectionHeader(committedLabel(s.current, b.base, b.scope), Modifier.weight(1f))
            // The heading has more room above its text than below; the dots move down with the text.
            Box(Modifier.offset(y = (Tokens.sp10 - Tokens.sp2) / 2)) { MoreButton { close -> CommittedMenu(s, close) } }
        }
    }
    if (b.commits.isNotEmpty()) commitRows(s)
    val files = s.shown?.files
    if (files == null) {
        item {
            if (s.load.state.error.isEmpty()) {
                Loading("Loading the commit…")
            } else {
                MoreRow("Could not load the commit, try again", s.load.onRetry, start = Tokens.listPad)
            }
        }
        return
    }
    if (files.isEmpty()) item { HintLine("No changes") }
    if (files.isNotEmpty() && b.commits.isNotEmpty()) item { SectionHeader("Files changed") }
    val few = shownRows(files.size, Committed.FILES in s.open.value)
    items(files.take(few), key = { "since:${it.path}" }) { CommittedFile(it, s) }
    if (few < files.size) {
        item { MoreRow("Show ${files.size - few} more", { s.open.value += Committed.FILES }, start = Tokens.listPad) }
    }
}

private fun LazyListScope.commitRows(s: Committed) {
    val commits = s.branch.commits
    val few = shownRows(commits.size, Committed.COMMITS in s.open.value)
    val now = System.currentTimeMillis()
    items(commits.take(few), key = { it.hash }) { c -> CommitLine(c, now, s) }
    if (few < commits.size) {
        item {
            MoreRow("Show ${commits.size - few} more commits", {
                s.open.value += Committed.COMMITS
            }, start = Tokens.listPad)
        }
    }
    if (s.pick != null && commits.size > 1) {
        item { MoreRow("Show the files of all commits", { s.pickCommit(null) }, start = Tokens.listPad) }
    }
}

@Composable
private fun CommitLine(c: GitCommit, now: Long, s: Committed) = ItemRow(
    c.subject,
    { s.pickCommit(c.hash.takeIf { it != s.pick }) },
    RowLead.None,
    time = agoShort(c.at, now),
    selected = s.pick == c.hash
)

@Composable
private fun CommittedFile(f: PrFile, s: Committed) = Column {
    DiffFileRow(f) { s.patches.value = toggledOpen(s.patches.value, f.path) }
    if (f.path in s.patches.value && s.load.diffs != null) {
        val none = if (s.shown?.diff.isNullOrEmpty()) "Diff too large to show" else "No diff"
        PatchView(s.load.diffs[f.path] ?: none, f.path)
    }
}

@Composable
private fun ColumnScope.CommittedMenu(s: Committed, close: () -> Unit) {
    if (s.current != s.branch.base && s.branch.scope != UNCOMMITTED) {
        MenuItem("Compare against…", "git-branch", {
            close()
            s.onBases()
        })
    }
    MenuItem(if (s.allOpen) "Collapse all files" else "Expand all files", "", {
        close()
        s.toggleAll()
    })
    MenuItem("Uncommitted changes", "", {
        close()
        s.choice.toggleUncommitted()
    }, checked = s.choice.scope == UNCOMMITTED)
    MenuItem("Hide whitespace changes", "", {
        close()
        s.choice.toggleWs()
    }, checked = s.choice.hideWs)
}
