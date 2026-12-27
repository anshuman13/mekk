package no.pradhan.agentview.nativeapp.ops.pulls

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.layout.layout
import androidx.compose.ui.unit.Constraints
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.SwipeAction
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.aboveSnacks
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.plural
import kotlinx.coroutines.delay
import no.pradhan.agentview.nativeapp.app.PageText
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.pageText
import no.pradhan.agentview.nativeapp.chat.findings.openFindings
import no.pradhan.agentview.nativeapp.folders.folderOf
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.ui.FolderHeader
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.LocalAway
import no.pradhan.agentview.nativeapp.ui.Markdown
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.workspace.Chevron
import no.pradhan.agentview.nativeapp.workspace.DiffFileRow
import no.pradhan.agentview.nativeapp.workspace.PrFile
import no.pradhan.agentview.nativeapp.workspace.parentOf
import no.pradhan.agentview.nativeapp.workspace.shownCwd

private const val LOOK_MS = 30_000L
private const val SAVE_MS = 800L

// With more files than this they stand by folder, closed.
private const val MOST_FILES = 10

// What a long text shows before "Show all".
private const val TEXT_LINES = 6

private const val ALSO_WIDTH = 1.5f

internal val Edge = Modifier.padding(horizontal = Tokens.listPad)

// One pull request: what is going on, its text, a row for each page behind it, its files, and at the foot the one
// button that leads on. The server writes the line and the button. onSend: your review went out.
@Composable
internal fun PullScreen(
    hub: Hub,
    chat: String,
    number: Int,
    onBack: () -> Unit,
    onList: () -> Unit,
    onSend: () -> Unit,
    onMerge: (ActedPull) -> Unit
) {
    val places = rememberSaveable(chat, number) { mutableStateOf(listOf<String>()) }
    val p = remember(hub, chat, number) { PullReading(hub, number, places) }
    val (load, reload) = rememberLoad(chat, number) { p.load() }
    SideEffect {
        p.reload = reload
        p.onSent = onSend
    }
    KeepFresh(hub, p)
    TellPage { pullText(p) }
    val back = { if (!p.back()) onBack() }
    BackHandler(onBack = back)
    var merging by remember(p) { mutableStateOf(false) }
    val merge = { merging = true }
    var picks by remember(p) { mutableStateOf(false) }
    Column(Modifier.fillMaxSize()) {
        val folder by hub.store.state.select { st -> shownCwd(st).orEmpty() }
        val ws by hub.workspace.collectAsStateWithLifecycle()
        val menu: @Composable RowScope.() -> Unit = {
            RoundMore { close -> PullMenu(p, merge, { picks = true }, close) }
        }
        FolderHeader(folderName(ws.folderOf(folder)), back, menu.takeIf { p.shown != null })
        Notes(p)
        Box(Modifier.weight(1f)) {
            PageBody {
                when {
                    p.shown != null -> PullBody(hub, p)
                    load.error.isEmpty() -> Loading("Loading the pull request\u2026", small = false)
                    else -> {
                        // The line over the page says it when the Mac is away.
                        val why = load.error.takeUnless { LocalAway.current }
                        NotLoaded("The pull request did not load", small = false, detail = why, onRetry = reload)
                    }
                }
            }
        }
        if (p.shown != null) {
            Box(Modifier.aboveSnacks(hub.shell.snackFloor)) { Foot(p, merge, onList) }
        }
    }
    PullQuestions(p)
    if (merging) MergeQuestion(hub, p, onMerge) { merging = false }
    if (picks) WaySheet(hub, p) { picks = false }
}

// Looks for new commits, hears what the agent found, and saves the text of your review a moment after the last key.
@Composable
private fun KeepFresh(hub: Hub, p: PullReading) {
    WhileStarted(p) {
        // At once when the app comes back to the page.
        while (true) {
            if (p.shown != null) p.look()
            delay(LOOK_MS)
        }
    }
    val cwd by hub.store.state.select { it.session?.cwd.orEmpty() }
    val found by hub.findings.select(cwd, p) { it[cwd to p.number.toString()] }
    LaunchedEffect(p, found) { if (p.shown != null) p.reload() }
    LaunchedEffect(p, p.text) {
        delay(SAVE_MS)
        p.saveText()
    }
    DisposableEffect(p) { onDispose { p.saveText() } }
}

@Composable
private fun PullBody(hub: Hub, p: PullReading) = when (val view = p.view) {
    PullView.Top -> TopPage(hub, p)
    is PullView.File -> FilePage(hub, p, view.path)
    PullView.Review -> ReviewPage(p)
    PullView.Checks -> ChecksPage(p)
    PullView.Comments -> CommentsPage(p)
    PullView.Commits -> CommitsPage(p)
    PullView.Found -> FoundPage(hub, p)
}

// Why the last press did nothing, and the chat that is made.
@Composable
private fun Notes(p: PullReading) {
    val pad = Edge.padding(vertical = Tokens.sp4)
    val link = openLink()
    p.refused?.let { why ->
        // GitHub's page has the people who can review it.
        val url = p.shown?.d?.url?.takeIf { it.isNotEmpty() && lacksReview(why) }
        Banner(
            why,
            pad,
            status = Status.Err,
            action = url?.let { "Ask somebody" },
            onAction = { url?.let(link) },
            onDismiss = { p.refused = null }
        )
    }
    if (p.making.isNotEmpty()) Banner("${p.making}\u2026", pad)
}

private fun mergeLabel(r: PullReview) =
    if (r.merge?.stops == true) "Merge anyway" else "Merge".takeIf { !r.mine }

@Composable
private fun PullMenu(p: PullReading, onMerge: () -> Unit, onWay: () -> Unit, close: () -> Unit) {
    val link = openLink()
    val url = p.shown?.d?.url.orEmpty()
    val r = p.review
    val free = r.newer == null && !p.sending
    val item = @Composable { text: String, icon: String, on: Boolean, run: () -> Unit ->
        MenuItem(text, icon, {
            close()
            run()
        }, enabled = on)
    }
    if (p.open) {
        item("Ask the agent to review", "sparkle", true, p::askAgent)
        item("Open the branch in a new chat", "git-branch", p.making.isEmpty(), p::openBranch)
        if (!r.mine && r.approve != null && r.sent?.sha != r.sha) {
            item("Approve without reading", "check", free, p::approve)
        }
        // The main button merges your own when nothing stands in the way.
        mergeLabel(r)?.let { item(it, "git-merge", free, onMerge) }
        item("How to merge", "git-branch", true, onWay)
    }
    item("Open on GitHub", "link-external", url.isNotEmpty()) { link(url) }
}

// What a chat reads of it.
private fun pullText(p: PullReading): PageText = pageText("Pull request", "#${p.number}") {
    val d = p.shown?.d ?: return@pageText
    val r = p.review
    fact("Title", d.title)
    fact("Now", r.line)
    fact("Description", d.body)
    list("Checks", d.checks.map { "${it.name}: ${it.state}" })
    list("Reviews", d.reviews.map { "${it.author}, ${it.state}: ${it.body}" })
    list(
        "Comments on lines",
        d.threads.filter { !it.solved }.flatMap { t ->
            t.comments.map { "${t.path}:${t.line}, ${it.author}: ${it.text}" }
        }
    )
    list("Files", d.files.map { "${it.path} +${it.additions} -${it.deletions}${if (p.isRead(it)) ", read" else ""}" })
    list("Your comments, not sent", r.comments.map { "${it.where}: ${it.text}" })
    when (val view = p.view) {
        is PullView.File -> fact("Open file", view.path)
        PullView.Review -> fact("Your review", r.summary)
        else -> Unit
    }
}

@Composable
internal fun PageTitle(title: String, under: String) {
    SectionHeader(title)
    if (under.isNotEmpty()) HintLine(under)
}

// There are commits you have not seen.
@Composable
internal fun NewerNote(p: PullReading, button: Boolean) {
    val newer = p.review.newer ?: return
    val read = "Read the new changes".takeIf { button }
    Banner(newer.text, Edge.padding(vertical = Tokens.sp4), action = read, onAction = p::readNew)
}

@Composable
private fun TopPage(hub: Hub, p: PullReading) {
    val d = p.shown?.d ?: return
    val r = p.review
    var folders by rememberSaveable(p.number) { mutableStateOf(listOf<String>()) }
    // Once you are done with it the text says nothing new.
    val text = d.body.trim().takeIf { it.isNotEmpty() && r.newer == null && (r.button ?: r.also) != null }
    LazyColumn(Modifier.fillMaxSize(), p.list("")) {
        item {
            LargeTitle(d.title, lines = Int.MAX_VALUE)
            if (r.line.isNotEmpty()) HintLine(r.line)
        }
        item { NewerNote(p, button = false) }
        if (text != null) item { PullText(text) }
        pullRows(hub, p, d)
        fileRows(p, d.files, folders) { folders = if (it in folders) folders - it else folders + it }
        item { Spacer(Modifier.padding(bottom = Tokens.sp8)) }
    }
}

// Six lines of a longer text, and Show all.
@Composable
private fun PullText(text: String) {
    var all by rememberSaveable(text) { mutableStateOf(false) }
    var cut by remember(text) { mutableStateOf(false) }
    Column {
        val short = Modifier.clipToBounds().layout { m, c ->
            val whole = m.measure(c.copy(maxHeight = Constraints.Infinity))
            val most = (Type.body.lineHeight.toPx() * TEXT_LINES).toInt()
            cut = whole.height > most
            layout(whole.width, minOf(whole.height, most)) { whole.place(0, 0) }
        }
        Column(Edge.padding(vertical = Tokens.sp2)) { Markdown(text, if (all) Modifier else short) }
        if (cut && !all) MoreRow("Show all", { all = true }, start = Tokens.listPad)
    }
}

// A row for each page behind this one.
private fun LazyListScope.pullRows(hub: Hub, p: PullReading, d: PullRequestDetail) {
    val rows = p.review.rows
    rows.agent?.let { a ->
        item {
            LeadRow("What the agent found", a.text) {
                when {
                    a.opensChat() -> hub.showChat(a.chat)
                    p.review.mine -> hub.openFindings(hub.pageChat, p.number.toString())
                    else -> p.go(PullView.Found)
                }
            }
        }
    }
    if (d.checks.isNotEmpty()) item { LeadRow("Checks", rows.checks) { p.go(PullView.Checks) } }
    item { LeadRow("Comments", rows.comments) { p.go(PullView.Comments) } }
    item { LeadRow("Commits", d.commits.size.toString()) { p.go(PullView.Commits) } }
}

@Composable
private fun LeadRow(title: String, end: String, onClick: () -> Unit) =
    ItemRow(title, onClick, RowLead.None, time = end, trailing = { Chevron() })

private fun LazyListScope.fileRows(
    p: PullReading,
    files: List<PrFile>,
    open: List<String>,
    onFolder: (String) -> Unit
) {
    if (files.isEmpty()) return
    if (files.size <= MOST_FILES) {
        item { SectionHeader("Files") }
        items(files, key = { it.path }) { FileRow(p, it) }
        return
    }
    item { SectionHeader("${files.size} files") }
    files.groupBy { parentOf(it.path) }.forEach { (folder, inside) ->
        item(key = "folder $folder") { FolderRow(p, folder, inside, folder in open) { onFolder(folder) } }
        if (folder in open) items(inside, key = { it.path }) { FileRow(p, it) }
    }
}

@Composable
private fun FolderRow(p: PullReading, folder: String, files: List<PrFile>, open: Boolean, onClick: () -> Unit) {
    val count = plural(files.size, "file")
    ItemRow(
        folder.ifEmpty { "No folder" },
        onClick,
        RowLead.None,
        time = if (files.all(p::isRead)) "$count, read" else count,
        trailing = {
            val icon = if (open) "chevron-down" else "chevron-right"
            TileworkIcon(icon, null, Tokens.iconSm, tint = palette.fgMuted)
        }
    )
}

// One that is too long to show whole is never read.
@Composable
private fun FileRow(p: PullReading, f: PrFile) {
    val read = p.isRead(f)
    val mark = SwipeAction(if (read) "Mark as not read" else "Mark as read", "eye") {
        p.mark(f, if (read) "unread" else "read")
    }
    DiffFileRow(f, read, leads = true, mark = mark.takeIf { f.shown == null }) { p.go(PullView.File(f.path)) }
}

// The buttons where the thumb is.
@Composable
private fun Foot(p: PullReading, onMerge: () -> Unit, onList: () -> Unit) = when (val view = p.view) {
    PullView.Top -> TopFoot(p, onMerge, onList)
    is PullView.File -> {
        val label = if (p.unread(view.path) != null) "Next file" else "Finish the review"
        FootRow { Button(label, p::next, Modifier.weight(1f), ButtonVariant.Filled, ButtonSize.Lg, fill = true) }
    }
    PullView.Review -> ReviewFoot(p)
    PullView.Checks -> ChecksFoot(p)
    else -> Unit
}

@Composable
internal fun FootRow(content: @Composable RowScope.() -> Unit) =
    ButtonRow(Modifier.padding(vertical = Tokens.sp4), content)

@Composable
private fun TopFoot(p: PullReading, onMerge: () -> Unit, onList: () -> Unit) = FootRow {
    val r = p.review
    val each = Modifier.weight(1f)
    // Its words are longer than Merge.
    r.also?.let {
        val press = { p.act(it.act, onMerge) }
        Button(it.label, press, Modifier.weight(ALSO_WIDTH), size = ButtonSize.Lg, fill = true)
    }
    r.button?.let {
        // The answer to a merge is not here yet, or there is something you have not seen.
        val on = it.act != PullAct.MERGE || (r.newer == null && !p.sending)
        val press = { p.act(it.act, onMerge) }
        Button(it.label, press, each, ButtonVariant.Filled, ButtonSize.Lg, enabled = on, fill = true)
    }
    if (r.button == null && r.also == null) {
        Button("Back to the list", onList, each, size = ButtonSize.Lg, fill = true)
    }
}
