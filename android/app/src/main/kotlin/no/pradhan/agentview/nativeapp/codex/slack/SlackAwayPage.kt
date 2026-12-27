package no.pradhan.agentview.nativeapp.codex.slack

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Badge
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.Group
import io.github.anshuman13.tilework.Hairline
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.PickItem
import io.github.anshuman13.tilework.Picker
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.DAYS_PER_WEEK
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.meetings.safeHref
import no.pradhan.agentview.nativeapp.codex.sheets.MonthDays
import no.pradhan.agentview.nativeapp.codex.sheets.localDay
import no.pradhan.agentview.nativeapp.codex.sheets.namesOf
import no.pradhan.agentview.nativeapp.codex.ymd
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.LocalAway
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.RetryLoad
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.ui.WordsBox
import no.pradhan.agentview.nativeapp.ui.openLink
import java.time.LocalDate
import java.time.YearMonth

// Replies while you are away: the days, who to ask meanwhile, who never gets one and where, with a try before it
// starts, and what went out.

private const val NOBODY = "Nobody"
private const val DIRECT = "Direct messages"
private const val ASKS_SHOWN = 5

private enum class AwayPick { Days, Backup, Never, Where }

@Composable
internal fun SlackAwayPage(hub: Hub, st: CodexState, now: Long, back: () -> Unit, onTask: (Row) -> Unit) =
    Column(Modifier.fillMaxSize()) {
        val slack = rememberSlackReplies(hub)
        WhereHeader("comment", "Slack", back)
        val s = slack.state
        if (s == null) {
            AwayLoading(slack)
            return@Column
        }
        // What is chosen here, until it is started.
        var chosen by remember(s.config) { mutableStateOf(firstChoice(s, now)) }
        val runs = awayLine(s, slack.waits, now) != null
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(bottom = Tokens.sp16)) {
            LargeTitle("Reply while I am away")
            AwayFacts(chosen, s, namesOf(st), now, fixed = runs || hub.readOnly) { chosen = it }
            PageLine("Urgent messages wait for you.", Modifier.padding(vertical = Tokens.sp4))
            WhatIsSent(s)
            Asks(slack, s, st.items, now, onTask)
        }
        if (!hub.readOnly) FootButtons(hub.shell.snackFloor) { AwayButtons(slack, s, chosen, runs) }
    }

@Composable
private fun AwayLoading(slack: SlackReplies) {
    val scope = rememberCoroutineScope()
    when {
        slack.error == null -> Loading("Loading…", small = false)
        LocalAway.current -> EmptyState("Could not load", small = false)
        else -> EmptyState("Could not load", small = false) { RetryLoad({ scope.launch { slack.load() } }) }
    }
}

// The days are tomorrow to a week from then, unless some are set that are not over.
private fun firstChoice(s: SlackState, now: Long): SlackConfig {
    val c = s.config
    if (c.away.from.isNotEmpty() && c.away.to >= ymd(now)) return c
    val from = localDay(now).plusDays(1)
    return c.copy(away = c.away.copy(from = "$from", to = "${from.plusDays(DAYS_PER_WEEK - 1L)}"))
}

@Composable
private fun AwayButtons(slack: SlackReplies, s: SlackState, chosen: SlackConfig, runs: Boolean) {
    val on = !slack.saving
    if (!runs) {
        FootButton("Try it first", { slack.start(chosen, real = false) }, enabled = on)
        FootButton("Start", { slack.start(chosen, real = true) }, filled = true, enabled = on)
        return
    }
    if (slack.waits.isEmpty()) FootButton("Stop replying", { slack.setAutoSend(false) }, enabled = on)
    if (s.trying) FootButton("Start", { slack.start(s.config, real = true) }, filled = true, enabled = on)
}

private fun daysText(a: SlackAway) = if (a.from == a.to) awayDay(a.from) else "${awayDay(a.from)} to ${awayDay(a.to)}"

private fun placesText(channels: List<String>) =
    if (channels.isEmpty()) DIRECT else "$DIRECT and ${channels.joinToString(", ") { "#$it" }}"

@Composable
private fun AwayFacts(
    c: SlackConfig,
    s: SlackState,
    people: List<String>,
    now: Long,
    fixed: Boolean,
    onChange: (SlackConfig) -> Unit
) {
    var picking by remember { mutableStateOf<AwayPick?>(null) }
    val rows = listOf(
        Triple("Days", daysText(c.away), AwayPick.Days),
        Triple("Ask meanwhile", c.away.backup.ifEmpty { NOBODY }, AwayPick.Backup),
        Triple("Never gets a reply", c.escalate.joinToString(", ").ifEmpty { NOBODY }, AwayPick.Never),
        Triple("Where", placesText(c.channels), AwayPick.Where)
    )
    Group(Modifier.padding(top = Tokens.sp4)) {
        rows.forEachIndexed { i, (label, value, pick) ->
            if (i > 0) Hairline()
            SettingsRow(label, value = value, onClick = { picking = pick }.takeUnless { fixed })
        }
    }
    val close = { picking = null }
    when (picking) {
        AwayPick.Days -> DaysSheet(c.away, now, { onChange(c.copy(away = it)) }, close)
        AwayPick.Backup -> OnePerson(
            people,
            c.away.backup,
            { onChange(c.copy(away = c.away.copy(backup = it))) },
            close
        )
        AwayPick.Never -> NeverPicker(people, c.escalate, { onChange(c.copy(escalate = it)) }, close)
        AwayPick.Where -> WherePicker(s.watched, c.channels, { onChange(c.copy(channels = it)) }, close)
        null -> Unit
    }
}

@Composable
private fun OnePerson(people: List<String>, now: String, onPick: (String) -> Unit, close: () -> Unit) {
    val names = (listOf(now) + people).filter { it.isNotEmpty() }.distinct()
    val items = listOf(PickItem("", NOBODY, "close")) + names.map { PickItem(it, it, "person") }
    Picker("Ask meanwhile", items, setOf(now), {
        close()
        onPick(it)
    }, close, search = true)
}

@Composable
private fun NeverPicker(people: List<String>, now: List<String>, onPick: (List<String>) -> Unit, close: () -> Unit) {
    val items = (now + people).distinct().map { PickItem(it, it, "person") }
    val pick = { name: String -> onPick(if (name in now) now - name else now + name) }
    Picker("Never gets a reply", items, now.toSet(), pick, close, several = true, search = true)
}

@Composable
private fun WherePicker(watched: List<String>, now: List<String>, onPick: (List<String>) -> Unit, close: () -> Unit) {
    val all = listOf(emptyList<String>()) + listOf(watched).filter { it.isNotEmpty() }
    val items = all.mapIndexed { i, channels -> PickItem("$i", placesText(channels), "comment") }
    Picker("Where", items, setOf(if (now.isEmpty()) "0" else "1"), {
        close()
        onPick(all[it.toInt()])
    }, close)
}

// The first day, then the last one.
@Composable
private fun DaysSheet(set: SlackAway, now: Long, onPick: (SlackAway) -> Unit, close: () -> Unit) {
    val today = localDay(now)
    var month by remember { mutableStateOf(YearMonth.from(today)) }
    var from by remember { mutableStateOf<LocalDate?>(null) }
    val done = { first: LocalDate, last: LocalDate ->
        close()
        onPick(set.copy(from = "$first", to = "$last"))
    }
    Sheet(close, if (from == null) "First day" else "Last day") {
        MonthDays(month, { month = it }, from, from ?: today, past = false) { day ->
            val first = from
            if (first == null) from = day else done(first, day)
        }
        if (from == null) Button("Only today", { done(today, today) }, variant = ButtonVariant.Raised)
    }
}

// The two replies as people get them.
@Composable
private fun WhatIsSent(s: SlackState) {
    val texts = s.texts ?: return
    GroupName("What people get", first = true)
    WordsBox("When Mordin does not know the answer", "") {
        Text(texts.hold, style = Type.body, color = palette.fg)
    }
    WordsBox("Before an answer Mordin knows", "") { Text(texts.marker, style = Type.body, color = palette.fg) }
}

@Composable
private fun Asks(slack: SlackReplies, s: SlackState, items: List<Row>, now: Long, onTask: (Row) -> Unit) {
    val (tried, asks) = s.replies.partition { s.trying && it.status == "dry" }
    LastAsks("Would have been sent", tried, items, now, slack, onTask)
    LastAsks("Sent", asks, items, now, slack, onTask)
}

@Composable
private fun LastAsks(
    title: String,
    asks: List<SlackAsk>,
    items: List<Row>,
    now: Long,
    slack: SlackReplies,
    onTask: (Row) -> Unit
) {
    if (asks.isEmpty()) return
    var all by rememberSaveable(title) { mutableStateOf(false) }
    GroupName(title, first = true, inset = Tokens.listPad)
    (if (all) asks else asks.take(ASKS_SHOWN)).forEach { AskRow(it, items, now, slack, onTask) }
    val more = asks.size - ASKS_SHOWN
    if (!all && more > 0) MoreRow("Show $more more", { all = true }, start = Tokens.listPad)
}

// A tap opens the ask's task, or its Slack message once the task is gone.
@Composable
private fun AskRow(r: SlackAsk, items: List<Row>, now: Long, slack: SlackReplies, onTask: (Row) -> Unit) {
    val browse = openLink()
    val task = askTask(r, items)
    val link = safeHref(r.url)
    val open: (() -> Unit)? = when {
        task != null -> ({ onTask(task) })
        link != null -> ({ browse(link) })
        else -> null
    }
    val (label, tone) = askBadge(r, items)
    val again = "Mordin tries again".takeIf { r.trying }
    val leave: @Composable ColumnScope.(() -> Unit) -> Unit = { close -> LeaveOut(slack, r, close) }
    ListRow(
        listOfNotNull(r.who, r.chat).joinToString(" · "),
        listOfNotNull(slackWhen(r.at, now), again, r.text).joinToString(" · "),
        onClick = open,
        menu = leave.takeIf { r.trying },
        trailing = { Badge(label, tone) }
    )
}

@Composable
private fun LeaveOut(slack: SlackReplies, r: SlackAsk, close: () -> Unit) {
    MenuItem("Leave it out", "circle-slash", {
        close()
        slack.leaveOut(r.id)
    }, enabled = !slack.saving)
}
