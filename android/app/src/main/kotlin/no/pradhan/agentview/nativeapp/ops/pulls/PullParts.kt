package no.pradhan.agentview.nativeapp.ops.pulls

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.HintLine
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.Panel
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.leaveFinding
import no.pradhan.agentview.nativeapp.chat.allwork.Missing
import no.pradhan.agentview.nativeapp.chat.findings.FoundLines
import no.pradhan.agentview.nativeapp.chat.findings.NOT_LOADED
import no.pradhan.agentview.nativeapp.chat.transcript.firstLine
import no.pradhan.agentview.nativeapp.net.Finding
import no.pradhan.agentview.nativeapp.net.ReviewFindings
import no.pradhan.agentview.nativeapp.ui.DiffLine
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.Markdown
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.workspace.Chevron
import no.pradhan.agentview.nativeapp.workspace.DiffRow
import no.pradhan.agentview.nativeapp.workspace.patchRows
import no.pradhan.agentview.nativeapp.workspace.rememberFindings

// The pages behind the rows: Checks, Comments, Commits and What the agent found.

private val CHECK_ORDER = listOf("failure", "pending")
private const val FOUND = "What the agent found"

// The checks that failed first, then the ones that run. A name can come twice, so a row's key is its place.
@Composable
internal fun ChecksPage(p: PullReading) {
    val d = p.shown?.d ?: return
    val link = openLink()
    val checks = d.checks.sortedBy { c -> CHECK_ORDER.indexOf(c.state).let { if (it < 0) CHECK_ORDER.size else it } }
    LazyColumn(Modifier.fillMaxSize()) {
        item { PageTitle("Checks", p.review.rows.checks) }
        itemsIndexed(checks) { _, c ->
            val (icon, word) = checkSign(c.state)
            ListRow(
                c.name,
                word,
                leading = {
                    val tint = if (c.state == "failure") palette.err else palette.fgMuted
                    TileworkIcon(icon, null, Tokens.icon, tint = tint)
                },
                trailing = { Chevron() },
                onClick = { link(c.url.takeIf { it.startsWith("http") } ?: "${d.url}/checks") }
            )
        }
    }
}

private fun checkSign(state: String) = when (state) {
    "success" -> "pass" to "Passed"
    "failure" -> "error" to "Failed"
    "pending" -> "sync" to "Running"
    else -> "circle-outline" to "No result"
}

@Composable
internal fun ChecksFoot(p: PullReading) {
    if (p.shown?.d?.checks.orEmpty().none { it.state == "failure" }) return
    FootRow {
        val on = p.making.isEmpty()
        val wide = Modifier.weight(1f)
        Button("Fix in a chat", p::fix, wide, ButtonVariant.Filled, ButtonSize.Lg, enabled = on, fill = true)
    }
}

// Yours that wait first, then those on lines, then what came with a review.
@Composable
internal fun CommentsPage(p: PullReading) {
    val d = p.shown?.d ?: return
    var all by rememberSaveable(p.number) { mutableStateOf(false) }
    val waits = p.review.comments
    val mine = waits.filter { it.reply == null }
    val (solved, open) = d.threads.partition { it.solved }
    val said = d.reviews.filter { it.body.isNotBlank() }
    LazyColumn(Modifier.fillMaxSize()) {
        val under = when (waits.size) {
            0 -> ""
            1 -> "1 is not sent yet"
            else -> "${waits.size} are not sent yet"
        }
        item { PageTitle("Comments", under) }
        items(mine) { MinePanel(p, it, "You, ${it.where}. ${it.note}", leads = true) }
        items(open) { ThreadPanel(p, it, listed = true) }
        items(said) { r -> SaidPanel(by(r.author + verdict(r.state), r.at, System.currentTimeMillis()), r.body) }
        if (mine.isEmpty() && said.isEmpty() && d.threads.isEmpty()) {
            item { HintLine("Nobody has written anything yet.") }
        }
        if (all) {
            items(solved) { ThreadPanel(p, it, listed = true) }
        } else if (solved.isNotEmpty()) {
            val text = if (solved.size == 1) "1 is solved" else "${solved.size} are solved"
            item { MoreRow(text, { all = true }, start = Tokens.listPad) }
        }
    }
}

// The newest first.
@Composable
internal fun CommitsPage(p: PullReading) {
    val d = p.shown?.d ?: return
    val link = openLink()
    LazyColumn(Modifier.fillMaxSize()) {
        item { PageTitle("Commits", "") }
        items(d.commits.asReversed(), key = { it.oid }) { c ->
            ItemRow(
                firstLine(c.message),
                { link("${d.url}/commits/${c.oid}") },
                RowLead.None,
                line = by(c.author, c.at, System.currentTimeMillis()),
                trailing = { Chevron() }
            )
        }
    }
}

private val CardEdge = Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp3)

@Composable
private fun Said(head: String, text: String) {
    Text(head, style = Type.subheadline, color = palette.fgMuted)
    Markdown(text)
}

@Composable
private fun SaidPanel(head: String, text: String) = Panel(CardEdge) { Said(head, text) }

@Composable
private fun PlainButton(label: String, onClick: () -> Unit) =
    Button(label, onClick, variant = ButtonVariant.Plain, size = ButtonSize.Sm)

// One of your comments that waits. leads: with the way to its line.
@Composable
internal fun MinePanel(p: PullReading, c: PullComment, head: String, leads: Boolean = false) = Panel(CardEdge) {
    MineWords(p, c, head, leads)
}

@Composable
private fun MineWords(p: PullReading, c: PullComment, head: String, leads: Boolean) = Column(
    verticalArrangement = Arrangement.spacedBy(Tokens.sp4)
) {
    Said(head, c.text)
    Row(horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
        if (leads && !c.gone) PlainButton("Go to the line") { p.toLine(c.path, c.side, c.line) }
        PlainButton("Change") { p.writing = WriteOn.Change(c) }
        PlainButton("Remove") { p.remove(c) }
    }
}

// A thread of GitHub with your answers that wait. listed: away from its line, so it says where it is.
@Composable
internal fun ThreadPanel(p: PullReading, t: PullThread, listed: Boolean = false) = Panel(CardEdge) {
    val now = System.currentTimeMillis()
    t.comments.forEachIndexed { i, c ->
        val who = if (c.mine) "You" else c.author
        Said(by(if (listed && i == 0) "$who, ${placeText(t.path, t.line)}" else who, c.at, now), c.text)
    }
    p.review.comments.filter { it.reply == t.id }.forEach { MineWords(p, it, "You. ${it.note}", leads = false) }
    Row(horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
        if (listed && t.line > 0 && !t.solved) PlainButton("Go to the line") { p.toLine(t.path, t.side, t.line) }
        PlainButton("Reply") { p.writing = WriteOn.Reply(t) }
    }
}

// What the agent found in another's pull request, one at a time: you keep it for your review or leave it out.
@Composable
internal fun FoundPage(hub: Hub, p: PullReading) {
    val read = rememberFindings(hub, p.number.toString())
    val review = read.review
    val f = review?.findings?.firstOrNull()
    when {
        review == null && read.failed -> Missing(NOT_LOADED, read.retry)
        review == null && read.loading -> Loading("Loading\u2026", small = false)
        review == null || f == null -> Column {
            val done = (review?.done ?: 0) > 0
            PageTitle(FOUND, if (done) "You have answered all of it." else "The agent found nothing.")
        }
        else -> OneFound(hub, p, review, f)
    }
}

@Composable
private fun OneFound(hub: Hub, p: PullReading, review: ReviewFindings, f: Finding) = Column(Modifier.fillMaxSize()) {
    val version = p.shown ?: return@Column
    val rows by produceState(emptyList<DiffRow>(), version, f.file) {
        value = withContext(Dispatchers.Default) { patchRows(version.patch(f.file)) }
    }
    val near = remember(rows, f) { around(rows, f.line) }
    var busy by remember { mutableStateOf(false) }
    val chat = hub.pageChat
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        val all = review.done + review.findings.size
        PageTitle("$FOUND, ${review.done + 1} of $all", "What you keep goes to ${version.d.author} with your review.")
        Column(Edge, verticalArrangement = Arrangement.spacedBy(Tokens.sp6)) {
            Text(placeText(f.file, f.line), style = Type.body, color = palette.fg)
            val lines = near?.first?.map { it.line } ?: f.code?.lines?.map { DiffLine(' ', it) }
            lines?.let { FoundLines(it, f.file) }
            Text(f.summary, style = Type.body, color = palette.fg)
            f.failure?.takeIf { it.isNotBlank() }?.let { Text(it, style = Type.body, color = palette.fg) }
        }
    }
    FootRow {
        val half = Modifier.weight(1f)
        val answered = { _: Boolean -> busy = false }
        Button("Leave it out", {
            busy = true
            hub.leaveFinding(chat, review, f, done = answered)
        }, half, size = ButtonSize.Lg, enabled = !busy, fill = true)
        Button("Keep", {
            busy = true
            p.keep(f, near?.second) { ok ->
                if (ok) hub.leaveFinding(chat, review, f, kept = true, done = answered) else busy = false
            }
        }, half, size = ButtonSize.Lg, enabled = !busy, fill = true)
    }
}
