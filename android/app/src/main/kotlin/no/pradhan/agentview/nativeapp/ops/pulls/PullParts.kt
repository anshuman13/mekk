package no.pradhan.agentview.nativeapp.ops.pulls

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.Panel
import io.github.anshuman13.tilework.PropChip
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Tag
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.fixFinding
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.leaveFinding
import no.pradhan.agentview.nativeapp.app.hub.pulls.pullPeople
import no.pradhan.agentview.nativeapp.app.menu.DEPLOY_ROUTE
import no.pradhan.agentview.nativeapp.chat.findings.FoundLines
import no.pradhan.agentview.nativeapp.net.Finding
import no.pradhan.agentview.nativeapp.ui.ChipLine
import no.pradhan.agentview.nativeapp.ui.DiffLine
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LoadState
import no.pradhan.agentview.nativeapp.ui.Markdown
import no.pradhan.agentview.nativeapp.ui.agoShort
import no.pradhan.agentview.nativeapp.ui.isoMillis
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.ui.rememberLoad
import no.pradhan.agentview.nativeapp.ui.select
import no.pradhan.agentview.nativeapp.workspace.DiffRow
import no.pradhan.agentview.nativeapp.workspace.NamedPress
import no.pradhan.agentview.nativeapp.workspace.patchRows
import no.pradhan.agentview.nativeapp.workspace.rememberFindings

// The parts of the page of a pull request: its state, what stands in the way, what everybody wrote and what happened.

private fun checksWord(d: PullRequestDetail) = when {
    d.checks.isEmpty() -> null
    d.checks.any { it.state == "failure" } -> "Checks failed"
    d.checks.any { it.state == "pending" } -> "Checks run"
    else -> "Checks passed"
}

@Composable
private fun checkIcon(state: String): Pair<String, Color> = when (state) {
    "success" -> "check" to palette.ok
    "failure" -> "close" to palette.err
    else -> "clock" to palette.fgMuted
}

private fun stateWord(d: PullRequestDetail) = when {
    d.state == "MERGED" -> "Merged"
    d.state == "CLOSED" -> "Closed"
    d.draft -> "Draft"
    d.stand.step == "ready" -> "Ready to merge"
    else -> "Open"
}

@Composable
private fun stateTint(d: PullRequestDetail) = when (d.state) {
    "MERGED" -> palette.primary
    "CLOSED" -> palette.err
    else -> palette.ok
}

// Its state, its checks and its conflicts in one line, which opens the details.
@Composable
internal fun StateChips(d: PullRequestDetail, onOpen: () -> Unit) = ChipLine(
    label = "Show the details",
    onOpen = onOpen
) {
    val icon = if (d.state == "MERGED") "git-merge" else "git-pull-request"
    PropChip(stateWord(d), icon = icon, tint = stateTint(d))
    checksWord(d)?.let { word ->
        val state = d.checks.firstOrNull { it.state == "failure" } ?: d.checks.firstOrNull { it.state == "pending" }
        val (sign, tint) = checkIcon(state?.state ?: "success")
        PropChip(word, icon = sign, tint = tint)
    }
    if (d.conflicts) PropChip("Conflicts", icon = "close", tint = palette.err)
    if (d.auto) PropChip("Merges when ready", icon = "clock")
}

// The session at work on it after a press here.
@Composable
internal fun rememberHelper(hub: Hub, p: PullReading): String? {
    val cwd = hub.pullHelpers[hub.pageChat to p.number]
    val live by hub.store.state.select { it.live }
    return live.firstOrNull { it.cwd == cwd && (it.running || it.pending > 0) }?.id
}

private class Note(
    val icon: String,
    val tint: Color,
    val title: String,
    val text: String = "",
    val buttons: List<NamedPress> = emptyList()
)

// What stands in the way of your own, or what comes after the merge.
@Composable
internal fun StandNote(hub: Hub, p: PullReading, d: PullRequestDetail) {
    val works = rememberHelper(hub, p) != null
    val step = d.stand.step.takeIf { it == "merged" || p.review.mine }
    val note = when {
        step == "merged" -> {
            val go = NamedPress("See what can go live") { hub.go(Place(DEPLOY_ROUTE)) }
            val live = p.merged?.live == true
            Note(
                "git-merge",
                palette.primary,
                d.stand.title,
                if (live) "Not live yet" else "",
                listOf(go).filter { live }
            )
        }
        step == "checks" && works -> Note("mark-half", palette.markGoing, "A session is fixing the checks")
        step == "conflicts" && works -> Note("mark-half", palette.markGoing, "A session is solving the conflicts")
        step == "checks" -> failedNote(p, d, openLink())
        step == "conflicts" -> {
            val self = NamedPress("Solve it yourself", run = p::solveSelf)
            Note("mark-failed", palette.err, d.stand.title, buttons = listOf(self))
        }
        else -> null
    }
    if (note != null) NoteBox(note)
}

@Composable
private fun failedNote(p: PullReading, d: PullRequestDetail, link: (String) -> Unit): Note {
    val failed = d.checks.filter { it.state == "failure" }
    val log = NamedPress("Open the log") { link(checkUrl(failed.first(), d)) }
    val again = NamedPress("Run again") { p.rerun(failed.first().url) }
    val names = failed.takeIf { it.size > 1 }?.joinToString { it.name }.orEmpty()
    return Note("mark-failed", palette.err, d.stand.title, names, listOf(log, again))
}

@Composable
private fun NoteBox(n: Note) = NoteBox(n.icon, n.tint, n.title, n.text, n.buttons)

// A mark with a title, a line under it and small buttons, in a box of its own.
@Composable
internal fun NoteBox(
    icon: String,
    tint: Color,
    title: String,
    text: String = "",
    buttons: List<NamedPress> = emptyList(),
    enabled: Boolean = true,
    more: @Composable () -> Unit = {}
) = Panel(Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp6)) {
    Row(horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
        TileworkIcon(icon, null, Tokens.icon, Modifier.padding(top = Tokens.sp1), tint = tint)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Tokens.sp2)) {
            Text(title, style = Type.headline, color = palette.fgStrong)
            if (text.isNotEmpty()) Text(text, style = Type.subheadline, color = palette.fgMuted)
            more()
            if (buttons.isNotEmpty()) {
                FlowRow(Modifier.padding(top = Tokens.sp3), horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
                    buttons.forEach { Button(it.label, it.run, size = ButtonSize.Sm, enabled = enabled) }
                }
            }
        }
    }
}

private fun checkUrl(c: PrCheck, d: PullRequestDetail) = c.url.takeIf { it.startsWith("http") } ?: "${d.url}/checks"

// The branch, who reviews it and each check, behind the line with its state.
@Composable
internal fun DetailSheet(
    p: PullReading,
    onAsk: () -> Unit,
    onDismiss: () -> Unit
) = Sheet(onDismiss, "Details", padded = false) {
    val d = p.shown?.d ?: return@Sheet
    Fact("git-branch", "Branch", "${d.base} \u2190 ${d.branch}")
    Fact("git-pull-request", "Number", "#${p.number}")
    d.people.forEach { who ->
        val (icon, tint) = verdictIcon(who.state)
        Fact(icon, if (who.you) "You" else who.name, who.text, tint)
    }
    if (p.open) {
        Fact("add", "Ask for a review", "") {
            onDismiss()
            onAsk()
        }
    }
    if (d.checks.isNotEmpty()) SectionHeader("Checks")
    d.checks.sortedBy { c -> CHECK_ORDER.indexOf(c.state).let { if (it < 0) CHECK_ORDER.size else it } }
        .forEach { CheckRow(p, it, checkUrl(it, d), onDismiss) }
}

@Composable
private fun verdictIcon(state: String): Pair<String, Color> = when (state) {
    "approved" -> "check" to palette.ok
    "changes" -> "close" to palette.err
    "commented" -> "comment" to palette.fgMuted
    else -> "clock" to palette.fgMuted
}

@Composable
private fun Fact(
    icon: String,
    name: String,
    value: String,
    tint: Color = palette.fgMuted,
    onClick: (() -> Unit)? = null
) = ListRow(
    name,
    leading = { TileworkIcon(icon, null, Tokens.icon, tint = tint) },
    trailing = { Text(value, style = Type.subheadline, color = palette.fgMuted) },
    onClick = onClick
)

@Composable
private fun CheckRow(p: PullReading, c: PrCheck, url: String, onDismiss: () -> Unit) {
    val link = openLink()
    val (icon, tint) = checkIcon(c.state)
    val word = when (c.state) {
        "failure" -> "Failed"
        "pending" -> "Runs"
        "success" -> "Passed"
        else -> "No result"
    }
    ListRow(
        c.name,
        leading = { TileworkIcon(icon, null, Tokens.icon, tint = tint) },
        trailing = {
            Text(word, style = Type.subheadline, color = if (c.state == "failure") tint else palette.fgMuted)
        },
        onClick = { link(url) },
        menuButton = false,
        menu = { close ->
            MenuItem("Open the log", "link-external", {
                close()
                link(url)
            })
            MenuItem("Run again", "refresh", {
                close()
                onDismiss()
                p.rerun(c.url)
            }, enabled = p.open && c.state != "pending")
        }
    )
}

private val CHECK_ORDER = listOf("failure", "pending")

// Who can be asked, besides those who are.
@Composable
internal fun PeopleSheet(
    hub: Hub,
    p: PullReading,
    onDismiss: () -> Unit
) = Sheet(onDismiss, "Ask for a review", padded = false) {
    val d = p.shown?.d ?: return@Sheet
    val (load, reload) = rememberLoad(hub.pageChat) { hub.pullPeople() }
    ListRow("Agent", leading = { TileworkIcon("sparkle", null, Tokens.icon, tint = palette.fgMuted) }, onClick = {
        onDismiss()
        p.askAgent()
    })
    if (load.data == null) LoadState("the people", load, reload)
    val known = d.people.map { it.name } + d.author
    load.data.orEmpty().filter { it !in known }.forEach { name ->
        ListRow(name, leading = { TileworkIcon("person", null, Tokens.icon, tint = palette.fgMuted) }, onClick = {
            onDismiss()
            p.askFor(name)
        })
    }
}

// The reviews, the threads, yours that wait and what the agent found. The solved ones are behind one line.
internal fun LazyListScope.talk(
    hub: Hub,
    p: PullReading,
    d: PullRequestDetail,
    found: List<Finding>,
    all: Boolean,
    onAll: () -> Unit
) {
    val said = d.reviews.filter { it.body.isNotBlank() }
    val (solved, open) = d.threads.partition { it.solved }
    val mine = p.review.comments.filter { it.reply == null }
    val agent = p.review.rows.agent
    if (listOf(said, d.threads, mine, found, listOfNotNull(agent)).all { it.isEmpty() }) return
    item { GroupName("Comments", first = true) }
    items(said) { r -> SaidRow(r.author, r.at, r.body, tag = verdictTag(r.state)) }
    items(open, key = { it.id }) { ThreadRow(p, it, listed = true) }
    items(mine, key = { it.id }) { MineRow(p, it, listed = true) }
    items(found) { f -> FoundRow(hub, p, f) }
    if (found.isEmpty() && agent != null) item { HintLine(agentLine(agent)) }
    if (all) {
        items(solved, key = { it.id }) { ThreadRow(p, it, listed = true) }
    } else if (solved.isNotEmpty()) {
        val text = if (solved.size == 1) "1 is solved" else "${solved.size} are solved"
        item { MoreRow(text, onAll, start = Tokens.headPad) }
    }
}

private fun agentLine(a: AgentRow) = when (a.text) {
    READING -> "The agent reads it"
    "No answer" -> "The agent stopped without an answer"
    "All answered" -> "You have answered all that the agent found"
    else -> "The agent found nothing"
}

private fun verdictTag(state: String) = when (state) {
    "APPROVED" -> "Approved"
    "CHANGES_REQUESTED" -> "Changes requested"
    else -> ""
}

// Who said it and when, what they said, and what can be done with it.
@Composable
internal fun SaidRow(
    who: String,
    at: String,
    text: String,
    tag: String = "",
    buttons: List<NamedPress> = emptyList(),
    more: @Composable () -> Unit = {}
) = Row(Edge.padding(vertical = Tokens.sp4), horizontalArrangement = Arrangement.spacedBy(Tokens.sp6)) {
    val now = System.currentTimeMillis()
    LetterMark(who)
    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Tokens.sp2)) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(Tokens.sp3)) {
            Text(who, style = Type.callout.copy(fontWeight = FontWeight.Medium), color = palette.fg)
            isoMillis(at).takeIf { it > 0 }?.let {
                Text("${agoShort(it, now)} ago", style = Type.callout, color = palette.fgQuiet)
            }
            if (tag.isNotEmpty()) Tag(tag)
        }
        Markdown(text)
        more()
        if (buttons.isNotEmpty()) {
            FlowRow(Modifier.padding(top = Tokens.sp3), horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
                buttons.forEach { Button(it.label, it.run, size = ButtonSize.Sm) }
            }
        }
    }
}

// The first letter of a name in a circle.
@Composable
private fun LetterMark(name: String) = Box(
    Modifier.padding(top = Tokens.sp1).size(Tokens.controlSm).background(palette.sunken, CircleShape)
        .clearAndSetSemantics { },
    contentAlignment = Alignment.Center
) { Text(name.take(1).uppercase(), style = Type.label, color = palette.fg) }

@Composable
internal fun ThreadRow(p: PullReading, t: PullThread, listed: Boolean = false) = Column {
    t.comments.forEachIndexed { i, c ->
        val last = i == t.comments.lastIndex
        val place = placeText(t.path, t.line).takeIf { listed && i == 0 }.orEmpty()
        val reply = NamedPress("Reply") { p.writing = WriteOn.Reply(t) }
        val line = NamedPress("Go to the line") { p.toLine(t.path, t.side, t.line) }
        val leads = listed && t.line > 0 && !t.solved
        SaidRow(
            if (c.mine) "You" else c.author,
            c.at,
            c.text,
            place,
            listOf(reply, line).filter {
                last && (it === reply || leads)
            }
        )
    }
    // One that waits from before stands under what it answers.
    p.review.comments.filter { it.reply == t.id }.forEach { MineRow(p, it) }
}

// One of your comments that waits for your review.
@Composable
internal fun MineRow(p: PullReading, c: PullComment, listed: Boolean = false) {
    val waits = if (c.gone) c.note else "Waits for your review"
    val buttons = listOf(
        NamedPress("Change") { p.writing = WriteOn.Change(c) },
        NamedPress("Remove") { p.remove(c) }
    )
    SaidRow("You", "", c.text, if (listed) "$waits, ${c.where}" else waits, buttons)
}

// On your own there is nobody to tell, so it is fixed or left.
@Composable
private fun FoundRow(hub: Hub, p: PullReading, f: Finding) {
    val review = rememberFindings(hub, p.number.toString()).review ?: return
    val chat = hub.pageChat
    var busy by remember(f) { mutableStateOf(false) }
    val version = p.shown ?: return
    val rows by produceState(emptyList<DiffRow>(), version, f.file) {
        value = withContext(Dispatchers.Default) { patchRows(version.patch(f.file)) }
    }
    val near = remember(rows, f) { around(rows, f.line) }
    val done = { _: Boolean -> busy = false }
    val once = { run: () -> Unit ->
        if (!busy) {
            busy = true
            run()
        }
    }
    val yes = if (p.review.mine) {
        NamedPress("Fix it") { once { hub.fixFinding(chat, review, f, done) } }
    } else {
        NamedPress("Keep as my comment") {
            once {
                p.keep(f, near?.second) { ok ->
                    if (ok) hub.leaveFinding(chat, review, f, kept = true, done = done) else busy = false
                }
            }
        }
    }
    val no = NamedPress(if (p.review.mine) "Leave it" else "Leave it out") {
        once { hub.leaveFinding(chat, review, f, done = done) }
    }
    val text = listOfNotNull(f.summary, f.failure?.takeIf { it.isNotBlank() }).joinToString("\n\n")
    SaidRow("Agent", "", text, "Found in ${placeText(f.file, f.line)}", listOf(yes, no)) {
        val lines = near?.first?.map { it.line } ?: f.code?.lines?.map { DiffLine(' ', it) }
        lines?.let { FoundLines(it, f.file) }
    }
}

@Composable
internal fun MomentRow(m: PullMoment) = Row(
    Edge.padding(vertical = Tokens.sp3),
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
    verticalAlignment = Alignment.CenterVertically
) {
    Box(Modifier.size(Tokens.sp4).border(Tokens.strokeBold, palette.fgQuiet, CircleShape))
    val ago = isoMillis(
        m.at
    ).takeIf { it > 0 }?.let { " \u00b7 ${agoShort(it, System.currentTimeMillis())} ago" }.orEmpty()
    Text(m.text + ago, style = Type.callout, color = palette.fgMuted)
}
