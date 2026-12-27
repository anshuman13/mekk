package no.pradhan.agentview.nativeapp.codex.slack

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.FloatingHeader
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.RowTime
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.plural
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.meetings.safeHref
import no.pradhan.agentview.nativeapp.codex.needs.brokenNow
import no.pradhan.agentview.nativeapp.codex.needs.stampOf
import no.pradhan.agentview.nativeapp.codex.overview.notConnected
import no.pradhan.agentview.nativeapp.codex.setup.NotConnected
import no.pradhan.agentview.nativeapp.codex.setup.button
import no.pradhan.agentview.nativeapp.codex.setup.fixLabel
import no.pradhan.agentview.nativeapp.codex.setup.rememberFix
import no.pradhan.agentview.nativeapp.codex.thread.sameDay
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.WhileStarted
import no.pradhan.agentview.nativeapp.ui.openLink

const val SLACK_AWAY = "slack:away"
private const val SCAN = "scan:slack"

@Composable
internal fun rememberSlackReplies(hub: Hub): SlackReplies {
    val origin by hub.origin.collectAsStateWithLifecycle()
    val app = LocalContext.current.applicationContext
    val stops = remember(hub, origin) { KeptSlackStops(app, hub.prefs, origin) }
    val slack = remember(stops) { SlackReplies(hub.api, hub.writes, stops, hub::notify) }
    WhileStarted(slack) { slack.load() }
    // A stop that waited has arrived.
    LaunchedEffect(slack) {
        stops.kept.now.map { stops.waits() }.distinctUntilChanged().drop(1).collect { slack.load() }
    }
    return slack
}

// What was decided and said in Slack today or this week, as Mordin read it.
@Composable
internal fun SlackPage(hub: Hub, st: CodexState, now: Long, back: () -> Unit, push: (String) -> Unit) =
    Column(Modifier.fillMaxSize()) {
        var week by rememberSaveable { mutableStateOf(false) }
        val reads = remember(hub) { SlackReads(hub, hub.api::readSlack) }
        val slack = rememberSlackReplies(hub)
        val briefs = remember(st.briefs, week, dayStart(now)) { slackBriefs(st.briefs, week, now) }
        val parts = remember(briefs, st.chats) { slackParts(briefs, st.chats) }
        FloatingHeader(onBack = back, actions = {
            RoundMore { close -> SlackMenu(SlackActs(hub, reads, slack, push), week, briefs, close) { week = !week } }
        })
        LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(bottom = Tokens.sp16)) {
            item(key = "title") {
                LargeTitle(if (week) "Slack this week" else "Slack")
                PageLine(if (reads.busy) "Reading Slack…" else readLine(briefs, st, now))
            }
            item(key = "fault") { SignedOut(hub, st) }
            item(key = "away") { Replying(slack, now) }
            if (parts.isEmpty()) item(key = "none") { NothingSaid(st) }
            parts.forEachIndexed { i, p ->
                item(key = "part-${p.name}") { GroupName(p.name, first = i == 0, inset = Tokens.listPad) }
                itemsIndexed(p.lines, key = { n, _ -> "${p.name}-$n" }) { _, line -> LineRow(line, now) }
            }
        }
    }

private fun readLine(briefs: List<Row>, st: CodexState, now: Long): String {
    val at = briefs.firstOrNull()?.long("to_at") ?: slackOk(st)?.takeIf { sameDay(it, now) }
    return at?.let { "Read ${if (sameDay(it, now)) "today at ${clock(it)}" else stampOf(it, now)}" }.orEmpty()
}

private fun slackOk(st: CodexState) = st.scans.firstOrNull { it.scan.startsWith("slack") }?.ok

@Composable
private fun LineRow(line: SlackLine, now: Long) {
    val open = openLink()
    val url = safeHref(line.url)
    ListRow(
        line.text,
        line.who.ifEmpty { null },
        trailing = { line.at?.let { RowTime(stampOf(it, now)) } },
        dense = true,
        onClick = url?.let { { open(it) } }
    )
}

@Composable
private fun NothingSaid(st: CodexState) {
    if (notConnected(st.scans, "slack")) {
        return NotConnected(
            "Slack is not connected",
            "Mordin then shows what people ask you there, and drafts the replies."
        )
    }
    EmptyState("Nothing new", hint = "Nobody wrote anything that matters to you.", icon = "comment")
}

@Composable
private fun Notice(text: String, action: String?, onAction: () -> Unit = {}) = Banner(
    text,
    Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
    status = Status.Neutral,
    action = action,
    onAction = onAction
)

// Slack is signed out or fails: since when, and the way back in.
@Composable
private fun SignedOut(hub: Hub, st: CodexState) {
    val connected by hub.connected.collectAsStateWithLifecycle()
    WhileStarted(connected) { if (connected) hub.setup.look() }
    val row = brokenNow(hub, st).firstOrNull { it.row.id.startsWith(SCAN) }?.row ?: return
    val since = slackOk(st)?.let { " It was last read at ${stampOf(it, System.currentTimeMillis())}." }.orEmpty()
    val button = row.button?.takeUnless { hub.readOnly }
    val fix = button?.let { rememberFix(hub, row, it) }
    val words = "${row.text.substringBefore(": ").trimEnd('.')}.$since New messages do not come in."
    Notice(words, button?.let(::fixLabel)) { fix?.invoke() }
}

@Composable
private fun Replying(slack: SlackReplies, now: Long) {
    val says = slack.state?.let { awayLine(it, slack.waits, now) } ?: return
    Notice(says, "Stop".takeIf { slack.waits.isEmpty() && !slack.saving }) { slack.setAutoSend(false) }
}

// Asks the hub to read Slack again.
private class SlackReads(private val hub: Hub, private val read: suspend () -> Int) {
    var busy by mutableStateOf(false)
        private set

    fun again() {
        if (busy) return
        busy = true
        var found = 0
        hub.writes.run("Slack was not read", { found = read() }) { ok ->
            busy = false
            val tasks = if (found == 0) "" else " and found ${plural(found, "task")}"
            if (ok) hub.notify("Mordin read Slack again$tasks")
            hub.viewModelScope.launch { hub.codex.sync() }
        }
    }
}

private class SlackActs(val hub: Hub, val reads: SlackReads, val slack: SlackReplies, val push: (String) -> Unit)

@Composable
private fun SlackMenu(acts: SlackActs, week: Boolean, briefs: List<Row>, close: () -> Unit, onWeek: () -> Unit) {
    val copy = rememberCopyText()
    val entry = @Composable { label: String, icon: String, on: Boolean, run: () -> Unit ->
        MenuItem(label, icon, {
            close()
            run()
        }, enabled = on)
    }
    entry("Read again", "sync", !acts.hub.readOnly && !acts.reads.busy, acts.reads::again)
    entry(if (week) "Today" else "This week", "calendar", true, onWeek)
    entry("Reply while I am away", "clock", true) { acts.push(SLACK_AWAY) }
    entry("Copy as text", "copy", briefs.isNotEmpty()) {
        copy(briefs.joinToString("\n\n") { it.str("text").orEmpty() }, "Slack")
    }
    // Shows only with the hub's own value, so it never starts from a guess.
    val config = acts.slack.state?.config ?: return
    val on = shown(config, acts.slack.waits).enabled
    MenuSeparator()
    entry(if (on) "Stop checking Slack" else "Check Slack", if (on) "circle-slash" else "play", !acts.slack.saving) {
        acts.slack.setEnabled(!on)
    }
}
