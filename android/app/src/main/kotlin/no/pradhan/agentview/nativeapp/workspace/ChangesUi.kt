package no.pradhan.agentview.nativeapp.workspace

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.Mono
import io.github.anshuman13.tilework.MoreButton
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.merge
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.branchDiff
import no.pradhan.agentview.nativeapp.app.hub.changes
import no.pradhan.agentview.nativeapp.app.hub.commitDetails
import no.pradhan.agentview.nativeapp.app.hub.gitNext
import no.pradhan.agentview.nativeapp.app.hub.pushNow
import no.pradhan.agentview.nativeapp.app.hub.readFile
import no.pradhan.agentview.nativeapp.app.hub.stagedFile
import no.pradhan.agentview.nativeapp.app.hub.undoChange
import no.pradhan.agentview.nativeapp.app.hub.undoFiles
import no.pradhan.agentview.nativeapp.app.nav.Framed
import no.pradhan.agentview.nativeapp.app.nav.PageFrame
import no.pradhan.agentview.nativeapp.app.pageText
import no.pradhan.agentview.nativeapp.codex.setup.GITHUB
import no.pradhan.agentview.nativeapp.codex.setup.SignInPage
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.ui.DiffLine
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.Loaded
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.select

private const val REFRESH_DEBOUNCE_MS = 300L
private const val PUSH_POLL_MS = 1_000L

// What the page of a commit opens.
class CommitOpens(val files: () -> Unit, val torn: (String) -> Unit, val commits: (String?) -> Unit)

// The open copy, or an empty text for the list, and the file that is open from it.
class CopiesPlace(val open: MutableState<String?>, val file: MutableState<String?>) {
    // For an agent that asks what is on screen.
    val told get() = open.value?.ifEmpty { "The list" }

    fun show(id: String) {
        file.value = null
        open.value = id
    }
}

// Where the page is: the file it shows, the pager's first file and its files, the files of the commit, or its commits.
private class ChangesPlace(
    val file: MutableState<String?>,
    val line: MutableState<Int?>,
    val pager: MutableState<List<String>?>,
    val kept: MutableState<List<String>>,
    val files: MutableState<Boolean>,
    // The commit that is picked there, or an empty text for all.
    val commits: MutableState<String?>,
    val copies: CopiesPlace
) {
    fun review(rows: List<ChangeRow>, row: ChangeRow) {
        pager.value = listOf(rows.indexOf(row).toString()) + rows.map { it.file.path }
    }

    fun show(path: String, at: Int?) {
        line.value = at
        file.value = path
    }
}

@Composable
private fun rememberPlace(chat: String) = ChangesPlace(
    rememberSaveable(chat) { mutableStateOf<String?>(null) },
    rememberSaveable(chat) { mutableStateOf<Int?>(null) },
    rememberSaveable(chat) { mutableStateOf<List<String>?>(null) },
    rememberSaveable(chat) { mutableStateOf(listOf<String>()) },
    rememberSaveable(chat) { mutableStateOf(false) },
    rememberSaveable(chat) { mutableStateOf<String?>(null) },
    CopiesPlace(
        rememberSaveable(chat) { mutableStateOf<String?>(null) },
        rememberSaveable(chat) { mutableStateOf<String?>(null) }
    )
)

// Source control: a box that says what comes next, the commit's message, and the files that go in on a page of their
// own. A file opens as its diff.
@Composable
fun ChangesScreen(hub: Hub, onBack: () -> Unit, frame: PageFrame? = null) {
    val chat by hub.store.state.select { it.shownId }
    val cwd by hub.store.state.select { s -> s.session?.cwd ?: s.live.firstOrNull { it.id == s.shownId }?.cwd ?: "" }
    val place = rememberPlace(chat)
    val (load, reload) = rememberLoad(chat) { hub.changes() }
    val next = rememberPush(hub, chat, load.data, reload)
    val link = openLink()
    val commit = load.data?.let {
        Committing(hub, chat, hub.commits.of(chat), next ?: it.next, it.status, reload, link)
    }
    val file = place.file.value
    val signing = hub.setup.signing?.takeIf { it.id == GITHUB }
    OpenWanted(hub, place.copies)
    TellChanges(cwd, place, commit)
    when {
        signing != null -> {
            // What comes next is another thing once you are signed in.
            DisposableEffect(Unit) { onDispose(reload) }
            BackHandler(onBack = hub.setup::cancel)
            SignInPage(hub.setup, signing)
        }
        place.copies.open.value != null -> KeptCopiesPage(hub, chat, place.copies)
        file != null -> FileScreen(hub, file, onBack = {
            place.file.value = null
            place.line.value = null
        }, line = place.line.value)
        place.pager.value != null -> OpenedChanges(hub, place, commit, reload)
        place.commits.value != null && commit != null -> CommitsPage(
            hub,
            commit.status,
            place.commits.value?.ifEmpty { null },
            onBack = { place.commits.value = null }
        )
        else -> {
            KeepFresh(hub, chat, reload)
            CommitPages(commit, load, place, reload, frame ?: changesFrame(onBack))
        }
    }
}

@Composable
private fun TellChanges(cwd: String, place: ChangesPlace, commit: Committing?) {
    val file = place.file.value
    TellPage {
        pageText("Source control", file?.substringAfterLast('/')) {
            fact("Folder", cwd)
            fact("Open file", file)
            fact("Line", place.line.value)
            fact("Kept copies", place.copies.told)
            // The place of the first one, then the paths.
            place.pager.value?.let { p -> fact("Open change", p.drop(1).getOrNull(p[0].toInt())) }
            fact("Next", if (commit?.draft?.pull?.words?.open == true) "New pull request" else commit?.step?.title)
            list("Changed files", commit?.rows.orEmpty().map { it.file.path })
        }
    }
}

// The copy that Open under a note asked for.
@Composable
private fun OpenWanted(hub: Hub, place: CopiesPlace) {
    val wanted by hub.wantsCopy.collectAsStateWithLifecycle()
    LaunchedEffect(wanted) {
        wanted?.let {
            place.show(it)
            hub.wantsCopy.value = null
        }
    }
}

// What comes next while a push runs, asked each second as long as the page is on screen. The files are read again once
// it has ended, as a pull before it may have changed them.
@Composable
private fun rememberPush(hub: Hub, chat: String, read: ChangesRead?, onEnd: () -> Unit): GitNext? {
    var asked by remember(chat, read) { mutableStateOf<GitNext?>(null) }
    val ended by rememberUpdatedState(onEnd)
    val running = (asked ?: read?.next)?.push?.takeIf { it.state == "running" }?.id
    WhileStarted(chat, running) {
        while (running != null) {
            delay(PUSH_POLL_MS)
            attempt {
                val push = hub.pushNow(chat)
                if (push?.id == running && push.state == "running") {
                    asked = (asked ?: read?.next)?.copy(push = push)
                } else {
                    asked = hub.gitNext(chat)
                    ended()
                }
            }
        }
    }
    return asked
}

// Reads again after a burst of changed files and ended commands, and when you come back to the app.
@Composable
internal fun KeepFresh(hub: Hub, chat: String, onChange: () -> Unit) {
    val reload by rememberUpdatedState(onChange)
    LaunchedEffect(hub, chat) {
        merge(hub.fileChanged, hub.commandEnded).collectLatest {
            delay(REFRESH_DEBOUNCE_MS)
            reload()
        }
    }
    var opened by remember(chat) { mutableStateOf(false) }
    WhileStarted(chat) {
        if (opened) reload()
        opened = true
    }
}

@Composable
private fun OpenedChanges(hub: Hub, place: ChangesPlace, commit: Committing?, reload: () -> Unit) {
    val open = place.pager.value ?: return
    val first = open[0].toInt()
    ChangesPager(
        hub,
        open.drop(1),
        first,
        place.kept.value.toSet(),
        onKeep = { place.kept.value += it },
        onRevert = { p ->
            val rest = open.drop(1) - p
            place.kept.value -= p
            reload()
            place.pager.value =
                if (rest.isEmpty()) null else listOf(minOf(first, rest.size - 1).toString()) + rest
        },
        onBack = {
            place.pager.value = null
            reload()
        },
        commit = commit
    )
}

// The page of the commit, and the one of its files over it.
@Composable
private fun CommitPages(
    commit: Committing?,
    load: Loaded<ChangesRead>,
    place: ChangesPlace,
    reload: () -> Unit,
    frame: PageFrame
) {
    var asksAll by remember { mutableStateOf(false) }
    // Read before the menu opens, as it says whether the last commit can change.
    val hash = commit?.next?.commits?.firstOrNull()?.hash
    val (last, _) = rememberLoad(hash) { hash?.let { commit.hub.commitDetails(it) } }
    val menu: @Composable ColumnScope.(() -> Unit) -> Unit = { close ->
        if (commit != null) ChangesMenu(commit, last.data, place, { asksAll = true }, close)
    }
    if (commit == null) return CommitPage(null, frame) { item { LoadState("the changes", load, reload) } }
    if (commit.draft.pull.words.open) {
        CommitPage(menu, changesFrame(commit.draft.pull::close)) { item { PullForm(commit) } }
    } else if (place.files.value && commit.rows.isNotEmpty()) {
        val lines = rememberLines(commit)
        ChangedFilesPage(
            commit,
            lines,
            { place.review(commit.rows, it) },
            { MoreButton(content = menu) },
            { place.files.value = false }
        )
    } else {
        CommitPage(menu, frame) {
            item { LoadState("the changes", load, reload) }
            item { NextUp(commit, place) }
        }
    }
    StopDialog(commit) { place.show(it.file, it.line) }
    if (asksAll) UndoAllDialog(commit) { asksAll = false }
}

private fun changesFrame(onBack: () -> Unit) =
    PageFrame({ menu -> PageHeader("Source control", onBack = onBack) { menu?.let { MoreButton(content = it) } } }, {})

@Composable
private fun CommitPage(
    menu: (@Composable ColumnScope.(close: () -> Unit) -> Unit)?,
    frame: PageFrame,
    content: LazyListScope.() -> Unit
) = Framed(frame, menu) {
    PageBody {
        LazyColumn(Modifier.fillMaxSize()) {
            content()
            item { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
        }
    }
}

@Composable
private fun NextUp(c: Committing, place: ChangesPlace) = Column {
    var asksAbort by remember { mutableStateOf(false) }
    val opens = CommitOpens(
        { place.files.value = true },
        { place.show(it, null) },
        { place.commits.value = it.orEmpty() }
    )
    c.doing?.let { HintLine(it) }
    c.step?.let { s -> StepBox(s, c, opens, { if (it == StepDoes.ABORT) asksAbort = true else c.act(it) }) }
    if (c.field != CommitField.HIDDEN) CommitFields(c, opens.files)
    c.also?.let { AlsoLine(it, c) }
    if (c.listed.isNotEmpty()) FilesRow(c, opens.files)
    if (c.nothing) {
        EmptyState("No changes", hint = "What a chat changes shows up here.", icon = "check", small = false)
    }
    Findings(c.hub, "local") { place.show(it.file, it.line) }
    if (asksAbort) AbortDialog(c) { asksAbort = false }
}

// The lines each changed file gained and lost.
@Composable
private fun rememberLines(c: Committing): Map<String, PrFile> {
    val chat by c.hub.store.state.select { it.shownId }
    val (load, _) = rememberLoad(chat, c.status.files, c.status.hashes) { c.hub.branchDiff(null, false, UNCOMMITTED) }
    return load.data?.files.orEmpty().associateBy { it.path }
}

@Composable
private fun UndoAllDialog(c: Committing, onDismiss: () -> Unit) {
    val (title, detail) = undoAllAsk(c.canUndo.size, c.canUndo.any { it.file.status in NEW })
    ConfirmDialog(title, detail, "Undo all", { c.undo(c.canUndo, all = true) }, danger = false, onDismiss = onDismiss)
}

private val NEW = setOf("?", "A")

@Composable
private fun AbortDialog(c: Committing, onDismiss: () -> Unit) {
    val action = c.step?.second?.label ?: "Abort"
    val what = if (action == "Abort") "Abort the ${c.next.operation}?" else "$action?"
    val detail = "The files go back to how they were before it. What you did to solve the conflicts is lost."
    ConfirmDialog(what, detail, action, { c.act(StepDoes.ABORT) }, onDismiss = onDismiss)
}

// Why the last commit cannot be changed, or null when it can.
private fun noAmend(next: GitNext, last: LastCommit?) = when {
    next.unpushed == 0 -> if (next.remote) "Pushed" else "No commit yet"
    last == null -> ""
    last.parents.size > 1 -> "A merge"
    else -> null
}

@Composable
private fun ChangesMenu(
    c: Committing,
    last: LastCommit?,
    place: ChangesPlace,
    onUndoAll: () -> Unit,
    close: () -> Unit
) {
    val item = @Composable { text: String, icon: String, on: Boolean, run: () -> Unit ->
        MenuItem(text, icon, {
            close()
            run()
        }, enabled = on)
    }
    item("Get the newest", "repo-pull", c.canPull) { c.pull() }
    val why = noAmend(c.next, last)
    MenuItem("Change the last commit", "edit", {
        close()
        if (c.amends) c.draft.endAmend() else last?.let(c.draft::amend)
    }, enabled = c.next.git && c.idle && !c.halted && why == null, checked = c.amends, value = why.orEmpty())
    item("Commits", "history", c.next.git) { place.commits.value = "" }
    item("Kept copies", "archive", true) { place.copies.show("") }
    if (c.rows.isNotEmpty()) item("Review the changes", "sparkle", true) { c.hub.askChat(REVIEW_LOCAL) }
    item("Refresh", "refresh", true, c.reload)
    if (c.canUndo.isNotEmpty()) {
        MenuSeparator()
        item("Undo all", "discard", c.idle, onUndoAll)
    }
}

// A line of a file that was held, with what puts its block back and what leaves it out of the commit or puts it in, or
// null where nothing can.
private class LineComment(
    val path: String,
    val row: DiffRow,
    // The old and the new lines of its change, else the line.
    val quote: String,
    val revert: (() -> Unit)?,
    val part: NamedPress?
)

// The changed files, one per page to swipe between, each a line diff with Keep and Undo below.
@Composable
fun ChangesPager(
    hub: Hub,
    paths: List<String>,
    start: Int,
    reviewed: Set<String>,
    onKeep: (String) -> Unit,
    onRevert: (String) -> Unit,
    onBack: () -> Unit,
    // The commit a change can be left out of.
    commit: Committing? = null
) {
    BackHandler(onBack = onBack)
    val pager = rememberPagerState(initialPage = start.coerceIn(0, maxOf(0, paths.size - 1))) { paths.size }
    var comment by remember { mutableStateOf<LineComment?>(null) }
    if (paths.isEmpty()) {
        LaunchedEffect(Unit) { onBack() }
        return
    }
    val at = pager.currentPage.coerceIn(0, paths.lastIndex)
    val path = paths[at]
    val scope = rememberCoroutineScope()

    Column(Modifier.fillMaxSize()) {
        PageHeader(path.substringAfterLast('/'), onBack = onBack, trailing = "${at + 1} of ${paths.size}")
        HorizontalPager(pager, Modifier.weight(1f), key = { paths.getOrElse(it) { "" } }) { page ->
            ReviewPage(hub, paths[page], commit) { comment = it }
        }
        PagerButtons(path in reviewed, !hub.readOnly, {
            onKeep(path)
            if (at < paths.lastIndex) scope.launch { pager.animateScrollToPage(at + 1) }
        }) { hub.undoFiles("revert", listOf(GitFile(path))) { if (it) onRevert(path) } }
    }
    comment?.let { c ->
        CommentSheet(
            "Comment on ${c.path.substringAfterLast('/')}:${c.row.no}",
            c.quote,
            onSend = { text -> hub.draftPrompt(commentPrompt(c.path, c.row, text)) },
            onRevert = c.revert?.takeIf { !hub.readOnly },
            part = c.part?.takeIf { !hub.readOnly },
            onDismiss = { comment = null }
        )
    }
}

@Composable
private fun PagerButtons(kept: Boolean, canUndo: Boolean, onKeep: () -> Unit, onUndo: () -> Unit) = ButtonRow(
    Modifier.padding(vertical = Tokens.sp4)
) {
    Button(if (kept) "Kept" else "Keep", onKeep, Modifier.weight(1f), fill = true)
    if (canUndo) {
        Button("Undo", onUndo, Modifier.weight(1f), variant = ButtonVariant.Plain, fill = true)
    }
}

@Composable
private fun ReviewPage(hub: Hub, path: String, commit: Committing?, onComment: (LineComment) -> Unit) {
    val tick = commit?.takeIf { !it.halted }?.tickOf(path)
    val (staged, readStaged) = rememberLoad(path, tick) { if (tick == Tick.HALF) hub.stagedFile(path) else null }
    val (load, reload) = rememberLoad(path, hub.pageChat) { hub.readFile(path) }
    val file = load.data
    when {
        file == null -> LoadState("the file", load, reload)
        file.error != null -> NotLoaded(fileError(file.error), small = false, raw = file.error, onRetry = reload)
        file.image -> EmptyState("Image file", small = false)
        file.binary -> EmptyState("Binary file", small = false)
        else -> {
            val lines = remember(file) { fileDiffLines(file.original, file.content) }
            val rows = remember(lines) { diffRows(lines, true) }
            NumberedDiffView(rows, langOf(path), true) { row ->
                val k = blockOf(lines, row.line)
                val revert = { hub.undoChange(path, revertBlock(lines, k), file.mtime) { reload() } }
                val own = k >= 0 && file.original.isNotEmpty()
                val goes = tick?.takeIf { own }?.let { goesIn(it, lines, file.original, staged.data) }
                val part = goes?.let {
                    partPress(k, it) { now ->
                        commit.stagePart(path, revertBlocks(lines, blocks(lines) - now), readStaged)
                    }
                }
                val quote = if (k >= 0) changeText(lines, k) else row.line.text
                onComment(LineComment(path, row, quote, revert.takeIf { own }, part))
            }
        }
    }
}

private fun partPress(k: Int, goes: Set<Int>, stage: (Set<Int>) -> Unit) = if (k in goes) {
    NamedPress("Leave out of the commit") { stage(goes - k) }
} else {
    NamedPress("Add to the commit") { stage(goes + k) }
}

// The changes of the file that go into the commit, or null while the staged text is not known.
private fun goesIn(tick: Tick, lines: List<DiffLine>, original: String, staged: GitRevFile?) = when (tick) {
    Tick.ON -> blocks(lines)
    Tick.OFF -> emptySet()
    Tick.HALF -> staged?.takeIf { it.exists && !it.binary }?.let {
        stagedBlocks(lines, fileDiffLines(original, it.content))
    }
}

// A comment on one line. What the line can do besides stands beside the send button.
@Composable
fun CommentSheet(
    title: String,
    quote: String,
    onSend: (String) -> Unit,
    onDismiss: () -> Unit,
    initial: String = "",
    sendLabel: String = "Send to composer",
    onRevert: (() -> Unit)? = null,
    part: NamedPress? = null,
    onRemove: (() -> Unit)? = null,
    onText: (String) -> Unit = {}
) {
    var text by rememberSaveable { mutableStateOf(initial) }
    Sheet(onDismiss, title, padded = false) {
        Column(
            Modifier.padding(horizontal = Tokens.listPad),
            verticalArrangement = Arrangement.spacedBy(Tokens.sp8)
        ) {
            if (quote.isNotEmpty()) Text(quote, style = Mono, color = palette.fgMuted)
            val typed = { t: String ->
                text = t
                onText(t)
            }
            TextField(text, typed, placeholder = "Comment", minLines = 2, maxLines = 6)
        }
        if (part != null) {
            Button(part.label, {
                part.run()
                onDismiss()
            }, Modifier.fillMaxWidth().padding(horizontal = Tokens.listPad).padding(top = Tokens.sp8), fill = true)
        }
        ButtonRow(Modifier.padding(top = Tokens.sp8)) {
            if (onRemove != null) {
                Button("Remove", {
                    onRemove()
                    onDismiss()
                }, Modifier.weight(1f), fill = true)
            }
            if (onRevert != null) {
                Button("Undo this change", {
                    onRevert()
                    onDismiss()
                }, Modifier.weight(1f), fill = true)
            }
            Button(sendLabel, {
                onSend(text)
                onDismiss()
            }, Modifier.weight(1f), variant = ButtonVariant.Filled, enabled = text.isNotBlank(), fill = true)
        }
    }
}
