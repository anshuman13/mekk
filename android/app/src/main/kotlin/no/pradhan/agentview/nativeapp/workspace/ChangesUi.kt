package no.pradhan.agentview.nativeapp.workspace

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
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
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.Mono
import io.github.anshuman13.tilework.MoreButton
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.merge
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.branchDiff
import no.pradhan.agentview.nativeapp.app.hub.changes
import no.pradhan.agentview.nativeapp.app.hub.commitDetails
import no.pradhan.agentview.nativeapp.app.hub.conflict
import no.pradhan.agentview.nativeapp.app.hub.git
import no.pradhan.agentview.nativeapp.app.hub.gitNext
import no.pradhan.agentview.nativeapp.app.hub.image
import no.pradhan.agentview.nativeapp.app.hub.pushNow
import no.pradhan.agentview.nativeapp.app.hub.readFile
import no.pradhan.agentview.nativeapp.app.hub.stagedFile
import no.pradhan.agentview.nativeapp.app.hub.undoChange
import no.pradhan.agentview.nativeapp.app.hub.undoFiles
import no.pradhan.agentview.nativeapp.app.nav.Framed
import no.pradhan.agentview.nativeapp.app.nav.PageFrame
import no.pradhan.agentview.nativeapp.app.pageText
import no.pradhan.agentview.nativeapp.chat.allwork.live
import no.pradhan.agentview.nativeapp.chat.chats.id
import no.pradhan.agentview.nativeapp.chat.design.stage
import no.pradhan.agentview.nativeapp.codex.jobs.of
import no.pradhan.agentview.nativeapp.codex.setup.GITHUB
import no.pradhan.agentview.nativeapp.codex.setup.SignInPage
import no.pradhan.agentview.nativeapp.codex.thread.canUndo
import no.pradhan.agentview.nativeapp.folders.rememberFolder
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.ops.OFF
import no.pradhan.agentview.nativeapp.ops.pulls.close
import no.pradhan.agentview.nativeapp.sessions.mark
import no.pradhan.agentview.nativeapp.ui.Big
import no.pradhan.agentview.nativeapp.ui.DiffLine
import no.pradhan.agentview.nativeapp.ui.FolderHeader
import no.pradhan.agentview.nativeapp.ui.FootRow
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.Loaded
import no.pradhan.agentview.nativeapp.ui.NamedPress
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.agoShort
import no.pradhan.agentview.nativeapp.ui.codeWrap
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.workspace.changes.ChangesFoot
import no.pradhan.agentview.nativeapp.workspace.changes.ClashPage
import no.pradhan.agentview.nativeapp.workspace.changes.MessageBox
import no.pradhan.agentview.nativeapp.workspace.changes.StepNote
import no.pradhan.agentview.nativeapp.workspace.changes.hasFoot

private const val REFRESH_DEBOUNCE_MS = 300L
private const val PUSH_POLL_MS = 1_000L

// The open copy, or an empty text for the list, and the file that is open from it.
class CopiesPlace(val open: MutableState<String?>, val file: MutableState<String?>) {
    // For an agent that asks what is on screen.
    val told get() = open.value?.ifEmpty { "The list" }

    fun show(id: String) {
        file.value = null
        open.value = id
    }
}

// Where the page is: the file it shows, the pager's first file and its files, the message, or the commits.
internal class ChangesPlace(
    val file: MutableState<String?>,
    val line: MutableState<Int?>,
    val pager: MutableState<List<String>?>,
    val writing: MutableState<Boolean>,
    // The lines of a stopped merge are being chosen.
    val solving: MutableState<Boolean>,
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
    remember(chat) { mutableStateOf(false) },
    rememberSaveable(chat) { mutableStateOf(false) },
    rememberSaveable(chat) { mutableStateOf<String?>(null) },
    CopiesPlace(
        rememberSaveable(chat) { mutableStateOf<String?>(null) },
        rememberSaveable(chat) { mutableStateOf<String?>(null) }
    )
)

// What is not committed: what comes next, the files with their ticks, and the commit at the foot. A file opens as its
// diff.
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
            commit,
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
            fact("Solving", "Which lines stay".takeIf { place.solving.value })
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
    val viewed = rememberViewed(hub)
    ChangesPager(
        hub,
        open.drop(1),
        first,
        onRead = { p ->
            val row = commit?.rows?.firstOrNull { it.file.path == p }
            if (row != null && !viewed.has(row, commit.status.hashes)) {
                viewed.toggle(
                    row,
                    commit.status.hashes
                )?.invoke()
            }
        },
        onRevert = { p ->
            val rest = open.drop(1) - p
            reload()
            place.pager.value =
                if (rest.isEmpty()) null else listOf(minOf(first, rest.size - 1).toString()) + rest
        },
        onBack = {
            place.pager.value = null
            reload()
        },
        commit = commit,
        onFile = { place.show(it, null) }
    )
}

@Composable
private fun CommitPages(
    commit: Committing?,
    load: Loaded<ChangesRead>,
    place: ChangesPlace,
    reload: () -> Unit,
    frame: PageFrame
) {
    if (commit == null) return Framed(frame) { PageBody { LoadState("the changes", load, reload) } }
    var asksAll by remember { mutableStateOf(false) }
    var asksAbort by remember { mutableStateOf(false) }
    // Read before the menu opens, as it says whether the last commit can change.
    val hash = commit.next.commits.firstOrNull()?.hash
    val (last, _) = rememberLoad(hash) { hash?.let { commit.hub.commitDetails(it) } }
    // The merge is over, here or elsewhere.
    LaunchedEffect(commit.places) { if (!commit.places) place.solving.value = false }
    val act = { does: StepDoes -> if (does == StepDoes.ABORT) asksAbort = true else commit.act(does) }
    val shown = if (commit.hasFoot()) PageFrame(frame.top) { ChangesFoot(commit, place, act) } else frame
    when {
        commit.draft.pull.words.open -> PullForm(commit)
        commit.places && place.solving.value -> ClashPage(commit, { asksAbort = true }, { place.show(it, null) }) {
            place.solving.value = false
        }
        else -> Framed(shown, { close -> ChangesMenu(commit, last.data, place, { asksAll = true }, act, close) }) {
            PageBody { ChangesList(commit, load, place, reload, act) }
        }
    }
    if (place.writing.value) MessageBox(commit) { place.writing.value = false }
    StopDialog(commit) { place.show(it.file, it.line) }
    if (asksAll) UndoAllDialog(commit) { asksAll = false }
    if (asksAbort) AbortDialog(commit) { asksAbort = false }
}

private fun changesFrame(onBack: () -> Unit) =
    PageFrame({ menu -> PageHeader("Changes", onBack = onBack) { menu?.let { MoreButton(content = it) } } }, {})

@Composable
private fun ChangesList(
    c: Committing,
    load: Loaded<ChangesRead>,
    place: ChangesPlace,
    reload: () -> Unit,
    onAct: (StepDoes) -> Unit
) {
    val step = c.step
    if (step != null && !c.next.git) return NoGit(step, c.idle, onAct)
    val viewed = rememberViewed(c.hub)
    val lines = rememberLines(c)
    LazyColumn(Modifier.fillMaxSize()) {
        item { LoadState("the changes", load, reload) }
        c.doing?.let { item { HintLine(it) } }
        if (step != null) item { StepNote(step, c, onAct) }
        c.also?.let { item { AlsoLine(it, c) } }
        if (c.rows.isNotEmpty()) item { GroupName(headingOf(c), first = true) }
        pickedBefore(c.draft.ticks, c.ticks, c.halted)?.let { item { HintLine(it) } }
        items(c.rows, key = { it.file.path }) { row ->
            ChangedRow(row, c, viewed, lines[row.file.path]) { place.open(row, c) }
        }
        if (step?.shows == StepShows.COMMITS && c.next.unpushed > 1) unpushedRows(c.next) { place.commits.value = it }
        item { Findings(c.hub, "local") { place.show(it.file, it.line) } }
        item { Spacer(Modifier.padding(bottom = Tokens.sp16)) }
    }
    if (c.nothing) EmptyState("No changes", icon = "diff-modified", small = false)
}

private fun ChangesPlace.open(row: ChangeRow, c: Committing) = when {
    !row.file.conflict -> review(c.rows.filter { !it.file.conflict }, row)
    c.places -> solving.value = true
    else -> show(row.file.path, null)
}

private fun headingOf(c: Committing) = when {
    c.tornRows.isNotEmpty() || c.count == c.rows.size -> files(c.rows.size)
    else -> "${c.count} of ${files(c.rows.size)}"
}

@Composable
private fun NoGit(s: CommitStep, on: Boolean, onAct: (StepDoes) -> Unit) = EmptyState(
    s.title,
    hint = s.under,
    icon = "git-commit",
    small = false,
    action = {
        s.main?.let { Button(it.label, { onAct(it.does) }, variant = ButtonVariant.Filled, enabled = on) }
    }
)

private fun LazyListScope.unpushedRows(next: GitNext, onOpen: (String) -> Unit) {
    items(
        next.commits,
        key = { it.hash }
    ) { c -> CommitRow(c.subject, agoShort(c.at, System.currentTimeMillis())) { onOpen(c.hash) } }
    val more = next.unpushed - next.commits.size
    if (more > 0) item { MoreRow("And $more more", { onOpen("") }, start = Tokens.headPad) }
}

// The quiet line with its button, while the filled one is the commit.
@Composable
private fun AlsoLine(also: AlsoStep, c: Committing) = ListRow(
    also.title,
    trailing = {
        Button(also.press.label, { c.act(also.press.does) }, size = ButtonSize.Sm, enabled = c.idle)
    }
)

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
    val action = abortWord(c)
    val detail = "The files go back to how they were before it. What you did to solve the conflicts is lost."
    ConfirmDialog("$action?", detail, action, { c.act(StepDoes.ABORT) }, onDismiss = onDismiss)
}

private fun abortWord(c: Committing) = "Stop the ${c.next.operation}"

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
    onAct: (StepDoes) -> Unit,
    close: () -> Unit
) {
    val item = @Composable { text: String, icon: String, on: Boolean, run: () -> Unit ->
        MenuItem(text, icon, {
            close()
            run()
        }, enabled = on)
    }
    item("Commits", "git-commit", c.next.git) { place.commits.value = "" }
    item("Get the newest", "repo-pull", c.canPull) { c.pull() }
    val why = noAmend(c.next, last)
    MenuItem("Change the last commit", "edit", {
        close()
        if (c.amends) {
            c.draft.endAmend()
        } else if (last != null) {
            c.draft.amend(last)
            place.writing.value = true
        }
    }, enabled = c.next.git && c.idle && !c.halted && why == null, checked = c.amends, value = why.orEmpty())
    item("Kept copies", "history", true) { place.copies.show("") }
    if (c.rows.isNotEmpty()) {
        val out = headingTick(c.ticks) == Tick.ON
        item(if (out) "Leave all files out" else "Put all files in", "check", c.idle, c::flipAll)
        item("Review the changes", "sparkle", true) { c.hub.askChat(REVIEW_LOCAL) }
    }
    item("Refresh", "refresh", true, c.reload)
    if (c.next.operation != null) {
        MenuSeparator()
        item(abortWord(c), "close", c.idle) { onAct(StepDoes.ABORT) }
    }
    if (c.canUndo.isNotEmpty()) {
        MenuSeparator()
        item("Undo all changes", "discard", c.idle, onUndoAll)
    }
}

// What a pressed line can do: put its change back, and leave it out of the commit or put it in, where it can.
private class PressedLine(val path: String, val row: DiffRow, val revert: (() -> Unit)?, val part: NamedPress?)

// The changed files, one per page to swipe between, with Undo and the way to the next one at the foot.
@Composable
fun ChangesPager(
    hub: Hub,
    paths: List<String>,
    start: Int,
    onRead: (String) -> Unit,
    onRevert: (String) -> Unit,
    onBack: () -> Unit,
    // The commit a change can be left out of.
    commit: Committing? = null,
    onFile: ((String) -> Unit)? = null
) {
    BackHandler(onBack = onBack)
    val pager = rememberPagerState(initialPage = start.coerceIn(0, maxOf(0, paths.size - 1))) { paths.size }
    var pressed by remember { mutableStateOf<PressedLine?>(null) }
    var asks by remember { mutableStateOf<String?>(null) }
    if (paths.isEmpty()) {
        LaunchedEffect(Unit) { onBack() }
        return
    }
    val at = pager.currentPage.coerceIn(0, paths.lastIndex)
    val path = paths[at]
    val scope = rememberCoroutineScope()
    val folder by hub.store.state.select { st -> shownCwd(st).orEmpty() }

    Column(Modifier.fillMaxSize()) {
        FolderHeader(rememberFolder(hub), onBack) {
            RoundMore { close -> OpenedMenu(hub, path, folder, onFile, close) }
        }
        HorizontalPager(pager, Modifier.weight(1f), key = { paths.getOrElse(it) { "" } }) { page ->
            ReviewPage(hub, paths[page], "${page + 1} of ${paths.size}", commit) { pressed = it }
        }
        PagerFoot(at == paths.lastIndex, !hub.readOnly, { asks = path }) {
            onRead(path)
            if (at == paths.lastIndex) onBack() else scope.launch { pager.animateScrollToPage(at + 1) }
        }
    }
    pressed?.let { ChangeSheet(hub, it) { pressed = null } }
    asks?.let { p ->
        UndoFileDialog({ asks = null }) { hub.undoFiles("revert", listOf(GitFile(p))) { if (it) onRevert(p) } }
    }
}

@Composable
private fun PagerFoot(last: Boolean, undoes: Boolean, onUndo: () -> Unit, onNext: () -> Unit) = FootRow {
    if (undoes) Big("Undo", onUndo, main = false)
    Big(if (last) "Back to the files" else "Next file", onNext, wide = NEXT_WIDTH)
}

@Composable
private fun UndoFileDialog(onDismiss: () -> Unit, onUndo: () -> Unit) = ConfirmDialog(
    "Undo this file?",
    "It goes back to the last commit. A copy is kept for 7 days.",
    "Undo",
    onUndo,
    danger = false,
    onDismiss = onDismiss
)

private const val NEXT_WIDTH = 1.6f

@Composable
private fun OpenedMenu(hub: Hub, path: String, cwd: String, onFile: ((String) -> Unit)?, close: () -> Unit) {
    onFile?.let {
        MenuItem("Open the file", "file", {
            close()
            it(path)
        })
    }
    MenuItem("Attach as context", "mention", {
        close()
        hub.draftPrompt(mentionOf(path, cwd) + " ")
    })
    CopyPathItems(path, cwd, name = false, close)
}

@Composable
private fun ChangeSheet(hub: Hub, l: PressedLine, onDismiss: () -> Unit) =
    Sheet(onDismiss, "${l.path.substringAfterLast('/')}, line ${l.row.no}", padded = false, full = false) {
        val row = @Composable { label: String, icon: String, run: () -> Unit ->
            ListRow(label, leading = { TileworkIcon(icon, null, Tokens.icon, tint = palette.fgMuted) }, onClick = {
                onDismiss()
                run()
            })
        }
        row("Show to the session", "comment") { hub.draftPrompt(commentPrompt(l.path, l.row, "")) }
        if (hub.readOnly) return@Sheet
        l.part?.let { row(it.label, "check", it.run) }
        l.revert?.let { row("Undo this change", "discard", it) }
    }

@Composable
private fun ReviewPage(hub: Hub, path: String, place: String, commit: Committing?, onPress: (PressedLine) -> Unit) {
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
            val counts = PrFile(path, lines.count { it.mark == '+' }, lines.count { it.mark == '-' })
            val around = DiffAround({
                Column {
                    Text(
                        place,
                        Modifier.padding(horizontal = Tokens.headPad, vertical = Tokens.sp2),
                        style = Type.callout,
                        color = palette.fgQuiet
                    )
                    DiffHead(counts)
                }
            }, {}, {})
            NumberedDiffView(rows, langOf(path), codeWrap, around = around, onPress = { row ->
                val k = blockOf(lines, row.line)
                val revert = { hub.undoChange(path, revertBlock(lines, k), file.mtime) { reload() } }
                val own = k >= 0 && file.original.isNotEmpty()
                val goes = tick?.takeIf { own }?.let { goesIn(it, lines, file.original, staged.data) }
                val part = goes?.let {
                    partPress(k, it) { now ->
                        commit.stagePart(path, revertBlocks(lines, blocks(lines) - now), readStaged)
                    }
                }
                onPress(PressedLine(path, row, revert.takeIf { own }, part))
            })
        }
    }
}

private fun partPress(k: Int, goes: Set<Int>, stage: (Set<Int>) -> Unit) = if (k in goes) {
    NamedPress("Leave this change out") { stage(goes - k) }
} else {
    NamedPress("Put this change in") { stage(goes + k) }
}

// The changes of the file that go into the commit, or null while the staged text is not known.
private fun goesIn(tick: Tick, lines: List<DiffLine>, original: String, staged: GitRevFile?) = when (tick) {
    Tick.ON -> blocks(lines)
    Tick.OFF -> emptySet()
    Tick.HALF -> staged?.takeIf { it.exists && !it.binary }?.let {
        stagedBlocks(lines, fileDiffLines(original, it.content))
    }
}

// A comment on one line.
@Composable
fun CommentSheet(
    title: String,
    quote: String,
    onSend: (String) -> Unit,
    onDismiss: () -> Unit,
    initial: String = "",
    sendLabel: String = "Send to composer",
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
        ButtonRow(Modifier.padding(top = Tokens.sp8)) {
            if (onRemove != null) {
                Button("Remove", {
                    onRemove()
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
