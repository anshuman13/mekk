package no.pradhan.agentview.nativeapp.ops.pulls

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.FloatingHeader
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.SwipeAction
import io.github.anshuman13.tilework.SwipeRow
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.aboveSnacks
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.delay
import no.pradhan.agentview.nativeapp.app.PageText
import no.pradhan.agentview.nativeapp.app.TellPage
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.pulls.openPull
import no.pradhan.agentview.nativeapp.app.pageText
import no.pradhan.agentview.nativeapp.folders.folderOf
import no.pradhan.agentview.nativeapp.sessions.folderName
import no.pradhan.agentview.nativeapp.ui.FolderHeader
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.LocalAway
import no.pradhan.agentview.nativeapp.ui.Markdown
import no.pradhan.agentview.nativeapp.ui.NotLoaded
import no.pradhan.agentview.nativeapp.ui.PageBody
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.ui.swipeMenu
import no.pradhan.agentview.nativeapp.workspace.PrFile
import no.pradhan.agentview.nativeapp.workspace.lineCounts
import no.pradhan.agentview.nativeapp.workspace.rememberFindings
import no.pradhan.agentview.nativeapp.workspace.shownCwd

private const val LOOK_MS = 30_000L
private const val SAVE_MS = 800L

private const val ALSO_WIDTH = 1.3f

internal val Edge = Modifier.padding(horizontal = Tokens.headPad)

// Which pull request, in the project of this session, with the list it came from.
class PullAt(val chat: String, val number: Int, val all: List<PullRequest>) {
    val row get() = all.firstOrNull { it.number == number && it.dir == dir }
    val dir get() = all.firstOrNull { it.number == number }?.dir.orEmpty()
}

// One pull request: its state, its text, its files, what everybody wrote and what happened, with the next step at the
// foot. A file and your review are pages over it. onSend: your review went out, or it was merged.
@Composable
internal fun PullScreen(hub: Hub, at: PullAt, onBack: () -> Unit, onSend: () -> Unit) {
    val places = rememberSaveable(at.chat, at.number) { mutableStateOf(listOf<String>()) }
    val p = remember(hub, at.chat, at.number) { PullReading(hub, at.number, places) }
    val (load, reload) = rememberLoad(at.chat, at.number) { p.load() }
    SideEffect {
        p.reload = reload
        p.onSent = onSend
    }
    KeepFresh(hub, p)
    TellPage { pullText(p) }
    val back = { if (!p.back()) onBack() }
    BackHandler(onBack = back)
    val over = remember(p) { PullOver() }
    Column(Modifier.fillMaxSize()) {
        PullHeader(hub, p, over, back)
        Notes(p)
        Box(Modifier.weight(1f)) {
            PageBody {
                when {
                    p.shown != null -> PullBody(hub, p, over)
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
            Box(Modifier.aboveSnacks(hub.shell.snackFloor)) { Foot(hub, p, at, over, onBack) }
        }
    }
    PullQuestions(p)
    PullSheets(hub, p, over, onSend)
}

// What is open over the page.
@Stable
internal class PullOver {
    var details by mutableStateOf(false)
    var merging by mutableStateOf(false)
    var ways by mutableStateOf(false)
    var closing by mutableStateOf(false)
    var people by mutableStateOf(false)
}

@Composable
private fun PullSheets(hub: Hub, p: PullReading, over: PullOver, onSend: () -> Unit) {
    if (over.merging) {
        MergeQuestion(hub, p, {
            p.merged = it
            p.reload()
            onSend()
        }) { over.merging = false }
    }
    if (over.ways) WaySheet(hub, p) { over.ways = false }
    if (over.details) DetailSheet(p, { over.people = true }) { over.details = false }
    if (over.people) PeopleSheet(hub, p) { over.people = false }
    if (over.closing) {
        ConfirmDialog(
            "Close this pull request?",
            "It is not merged. It can be opened again on GitHub.",
            "Close it",
            p::close,
            onDismiss = { over.closing = false }
        )
    }
}

@Composable
private fun PullHeader(hub: Hub, p: PullReading, over: PullOver, onBack: () -> Unit) {
    val title = p.shown?.d?.title
    val menu: @Composable RowScope.() -> Unit = {
        when (val view = p.view) {
            is PullView.File -> RoundMore { close -> FileMenu(p, view.path, close) }
            else -> RoundMore { close -> PullMenu(hub, p, over, close) }
        }
    }
    if (p.view != PullView.Top && title != null) {
        // The page behind it names the folder.
        return FloatingHeader(
            onBack = onBack,
            shown = { 1f },
            title = { OneLine(title, Modifier.weight(1f, fill = false), Type.headline, palette.fgStrong) },
            actions = menu.takeIf { p.view is PullView.File }
        )
    }
    val folder by hub.store.state.select { st -> shownCwd(st).orEmpty() }
    val ws by hub.workspace.collectAsStateWithLifecycle()
    FolderHeader(folderName(ws.folderOf(folder)), onBack, menu.takeIf { p.shown != null })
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
private fun PullBody(hub: Hub, p: PullReading, over: PullOver) = when (val view = p.view) {
    PullView.Top -> TopPage(hub, p, over)
    is PullView.File -> FilePage(hub, p, view.path)
    PullView.Review -> ReviewPage(p)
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

// Merge is at the foot when nothing stands in the way of yours, or of one you approved.
internal fun PullReading.canMerge() = review.mine || review.sent?.let {
    it.sha == review.sha && it.event == PullEvent.APPROVE
} == true
internal val PullReading.step get() = shown?.d?.stand?.step.orEmpty()

@Composable
private fun PullMenu(hub: Hub, p: PullReading, over: PullOver, close: () -> Unit) {
    val link = openLink()
    val copy = rememberCopyText()
    val url = p.shown?.d?.url.orEmpty()
    val r = p.review
    val free = p.newer == null && !p.sending
    val item = @Composable { text: String, icon: String, on: Boolean, run: () -> Unit ->
        MenuItem(text, icon, {
            close()
            run()
        }, enabled = on)
    }
    item("Copy link", "chain", url.isNotEmpty()) { copy(url, "Link") }
    item("Open on GitHub", "link-external", url.isNotEmpty()) { link(url) }
    if (!p.open || hub.readOnly) return
    item("Open the branch in a new session", "git-branch", p.making.isEmpty(), p::openBranch)
    item("Ask the agent to review", "sparkle", true, p::askAgent)
    if (!r.mine && r.approve != null && r.sent?.sha != r.sha) {
        item("Approve without reading", "check", free, p::approve)
    }
    MenuSeparator()
    val ready = p.step == "ready"
    if (p.canMerge() && !ready) {
        val on = p.shown?.d?.auto == true
        MenuItem("Merge when checks pass", "clock", {
            close()
            p.setAuto(!on)
        }, enabled = on || free, checked = on)
    }
    item("How to merge", "git-merge", true) { over.ways = true }
    if (!(ready && p.canMerge())) item("Merge anyway", "git-merge", free) { over.merging = true }
    if (r.mine) item("Close pull request", "close", !p.sending) { over.closing = true }
}

// A file that is too long to show whole is never read.
@Composable
private fun FileMenu(p: PullReading, path: String, close: () -> Unit) {
    val link = openLink()
    val copy = rememberCopyText()
    val d = p.shown?.d ?: return
    val f = p.shown?.file(path) ?: return
    if (f.shown == null) {
        val read = p.isRead(f)
        MenuItem(if (read) "Mark as not read" else "Mark as read", "check", {
            close()
            p.mark(f, if (read) "unread" else "read")
        })
    }
    MenuItem("Open on GitHub", "link-external", {
        close()
        link("${d.url.substringBefore("/pull/")}/blob/${d.sha}/$path")
    })
    MenuItem("Copy path", "copy", {
        close()
        copy(path, "Path")
    })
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
    fact("In the way", d.stand.title)
    when (val view = p.view) {
        is PullView.File -> fact("Open file", view.path)
        PullView.Review -> fact("Your review", r.summary)
        else -> Unit
    }
}

// There are commits you have not seen.
@Composable
internal fun NewerNote(p: PullReading) {
    val newer = p.newer ?: return
    Banner(newer, Edge.padding(vertical = Tokens.sp4), action = "Read the new changes", onAction = p::readNew)
}

@Composable
private fun TopPage(hub: Hub, p: PullReading, over: PullOver) {
    val d = p.shown?.d ?: return
    val found = rememberFindings(hub, p.number.toString()).review?.findings.orEmpty()
    var solved by rememberSaveable(p.number) { mutableStateOf(false) }
    LazyColumn(Modifier.fillMaxSize(), p.list("")) {
        item {
            LargeTitle(d.title, lines = Int.MAX_VALUE)
            StateChips(d) { over.details = true }
        }
        item { NewerNote(p) }
        item { StandNote(hub, p, d) }
        d.body.trim().takeIf { it.isNotEmpty() }?.let { text ->
            item { Column(Edge.padding(vertical = Tokens.sp6)) { Markdown(text) } }
        }
        if (d.files.isNotEmpty()) item { GroupName("Files changed", first = true) }
        items(d.files, key = { it.path }) { FileRow(p, it) }
        talk(hub, p, d, found, solved) { solved = true }
        if (d.moments.isNotEmpty()) item { GroupName("Activity", first = true) }
        items(d.moments) { MomentRow(it) }
        item { Spacer(Modifier.padding(bottom = Tokens.sp12)) }
    }
}

// A file you have read is muted.
@Composable
private fun FileRow(p: PullReading, f: PrFile) {
    val read = p.isRead(f)
    val mark = SwipeAction(if (read) "Mark as not read" else "Mark as read", "eye") {
        p.mark(f, if (read) "unread" else "read")
    }
    SwipeRow(null, mark.takeIf { f.shown == null }) {
        ListRow(
            AnnotatedString(
                f.path.substringAfterLast('/'),
                SpanStyle(color = if (read) palette.fgMuted else palette.fg)
            ),
            leading = { TileworkIcon("diff-modified", null, Tokens.icon, tint = palette.fgMuted) },
            trailing = { Text(lineCounts(f.additions, f.deletions), style = Type.subheadline) },
            menu = swipeMenu(listOfNotNull(mark.takeIf { f.shown == null })),
            menuButton = false,
            clamp = 1,
            onClick = { p.go(PullView.File(f.path)) }
        )
    }
}

// The next step, where the thumb is.
@Composable
private fun Foot(hub: Hub, p: PullReading, at: PullAt, over: PullOver, onList: () -> Unit) = when (val view = p.view) {
    PullView.Top -> TopFoot(hub, p, at, over, onList)
    is PullView.File -> FootRow {
        val label = when {
            p.unread(view.path) != null -> "Next file"
            p.review.mine || !p.open -> "Back to the page"
            else -> "Finish the review"
        }
        Big(label, p::next)
    }
    PullView.Review -> ReviewFoot(p)
}

@Composable
internal fun FootRow(content: @Composable RowScope.() -> Unit) =
    ButtonRow(Modifier.padding(vertical = Tokens.sp4), content)

@Composable
internal fun RowScope.Big(
    label: String,
    onClick: () -> Unit,
    main: Boolean = true,
    on: Boolean = true,
    wide: Float = 1f
) =
    Button(
        label,
        onClick,
        Modifier.weight(wide),
        if (main) ButtonVariant.Filled else ButtonVariant.Outlined,
        ButtonSize.Lg,
        enabled = on,
        fill = true
    )

@Composable
private fun TopFoot(hub: Hub, p: PullReading, at: PullAt, over: PullOver, onList: () -> Unit) = FootRow {
    val r = p.review
    val free = p.newer == null && !p.sending && !hub.readOnly
    val read = r.button?.takeIf { it.act == PullAct.ON }?.label ?: "Read the changes"
    when {
        p.step == "merged" || p.step == "closed" -> {
            val next = nextPull(at.all, at.dir, p.number)
            if (next == null) {
                Big("Back to the list", onList, main = false)
            } else {
                Big("Next pull request", { hub.openPull(next) })
            }
        }
        p.canMerge() && p.step == "ready" -> {
            if (r.mine) Big(read, p::read, main = false, wide = ALSO_WIDTH)
            Big("Merge", { over.merging = true }, on = free)
        }
        r.mine -> OwnFoot(hub, p, read)
        p.canMerge() -> Big(read, p::read)
        else -> {
            val done = r.button?.act == PullAct.FINISH
            Big("Review", { p.go(PullView.Review) }, main = done, on = free)
            Big(read, p::read, main = !done, wide = ALSO_WIDTH)
        }
    }
}

// What helps your own on while something stands in the way.
@Composable
private fun RowScope.OwnFoot(hub: Hub, p: PullReading, read: String) {
    val helper = rememberHelper(hub, p)
    when {
        helper != null -> Big("Open the session", { hub.showChat(helper) })
        p.step == "checks" -> Big("Fix in a session", p::fix, on = p.making.isEmpty())
        p.step == "conflicts" -> Big("Solve in a session", p::solve, on = p.making.isEmpty())
        else -> Big(read, p::read)
    }
}
