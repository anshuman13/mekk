package no.pradhan.agentview.nativeapp.codex.needs

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.plural
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.hourOf
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.meetings.dayInLine
import no.pradhan.agentview.nativeapp.codex.meetings.meetings
import no.pradhan.agentview.nativeapp.codex.overview.BriefLine
import no.pradhan.agentview.nativeapp.codex.overview.Need
import no.pradhan.agentview.nativeapp.codex.overview.allDay
import no.pradhan.agentview.nativeapp.codex.overview.briefLeft
import no.pradhan.agentview.nativeapp.codex.overview.briefToday
import no.pradhan.agentview.nativeapp.codex.overview.briefsByDay
import no.pradhan.agentview.nativeapp.codex.overview.dayMeetings
import no.pradhan.agentview.nativeapp.codex.overview.isCalendar
import no.pradhan.agentview.nativeapp.codex.overview.joined
import no.pradhan.agentview.nativeapp.codex.overview.nothingWaits
import no.pradhan.agentview.nativeapp.codex.overview.taskKey
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.RetryLoad
import no.pradhan.agentview.nativeapp.ui.RingState
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.RowText
import no.pradhan.agentview.nativeapp.ui.SaidText

// The morning brief as one of the things that need you: at most three things, each with why it matters today.

const val BRIEF = "brief"

// What of it still waits, null when there is no brief of today.
internal fun briefNow(st: CodexState, cards: List<Card>, profile: String?, now: Long): List<BriefLine>? {
    val lines = briefToday(st.briefs, profile, now) ?: return null
    val open = st.items.filter { !it.deleted && it.status == "open" }.map { taskKey(it.key) }
    val chats = cards.mapNotNull { c ->
        when (c) {
            is Card.Waits -> (c.need as? Need.Chat)?.chat?.let { it.id to chatName(it) }
            is Card.Other -> c.chat.chat to c.chat.title
            else -> null
        }
    }
    val waits = cards.map { it.key } + open
    return briefLeft(lines, waits.toSet(), chats.toMap())
}

private fun briefAt(st: CodexState, profile: String?, now: Long) =
    briefsByDay(st.briefs, profile)[dayStart(now)]?.maxOfOrNull { it.long("to_at") ?: 0L }?.takeIf { it > 0L }

internal fun briefLine(st: CodexState, cards: List<Card>, profile: String?, now: Long): NeedLine.Card? {
    // A quiet one has nothing to say once the morning is over.
    val left = briefNow(st, cards, profile, now)?.takeIf { it.isNotEmpty() || hourOf(now) < NOON } ?: return null
    val what = if (left.isEmpty()) "Nothing waits for you" else "${plural(left.size, "thing")} for today"
    return NeedLine.Card(BRIEF, "Your morning", joined(what, briefAt(st, profile, now)?.let(::clock)), "home")
}

private const val NOON = 12

internal class BriefDoes(
    val task: (Row) -> Unit,
    val need: (String) -> Unit,
    val keep: (Row, Pair<Long, Long>) -> Unit
)

@Composable
internal fun BriefBody(
    hub: Hub,
    st: CodexState,
    cards: List<Card>,
    profile: String?,
    now: Long,
    does: BriefDoes
) {
    LargeTitle("Your morning")
    briefAt(st, profile, now)?.let { PageLine("Today at ${clock(it)}") }
    val left = briefNow(st, cards, profile, now)
    if (left == null) return NoBrief(hub, st, now)
    brokenNow(hub, st).filter { isCalendar(it.row.id) }.forEach { SaidText(notRead(it, now)) }
    if (left.isEmpty()) {
        val today = dayMeetings(st.meetings, profile).filterNot(::allDay).sortedBy { it.startsAt }
        return SaidText(nothingWaits(today.map { meetingTitle(it) to (it.startsAt ?: 0L) }, now))
    }
    val (ended, first) = left.partition { it.key.startsWith("failed:") || it.key.startsWith("built:") }
    val tasks = st.items.filter { !it.deleted && it.status == "open" }.associateBy { taskKey(it.key) }
    val open = cards.map { it.key }.toSet()
    listOf("First" to first, "Since yesterday" to ended).filter { it.second.isNotEmpty() }.forEach { (name, lines) ->
        GroupName(name, first = true)
        lines.forEach { BriefRow(it, tasks[it.key], it.key in open, now, does) }
    }
}

// A notification can come before the brief itself.
@Composable
private fun NoBrief(hub: Hub, st: CodexState, now: Long) {
    var loading by remember { mutableStateOf(true) }
    val scope = rememberCoroutineScope()
    val sync = suspend {
        loading = true
        hub.codex.sync()
        loading = false
    }
    LaunchedEffect(Unit) { sync() }
    when {
        loading -> Loading("Loading the brief…")
        st.reached -> SaidText("There is no brief for ${dayInLine(now, now)}.")
        else -> EmptyState("Could not load the brief") {
            RetryLoad({ scope.launch { sync() } }, variant = ButtonVariant.Filled)
        }
    }
}

@Composable
private fun BriefRow(line: BriefLine, task: Row?, waits: Boolean, now: Long, does: BriefDoes) {
    val icon = when {
        line.key.startsWith("built:") -> "rocket"
        line.key.startsWith("failed:") -> "error"
        line.key.startsWith("chat:") -> "question"
        else -> "comment"
    }
    // The free time Mordin found for it, until it has it.
    val slot = line.slot.takeIf { it.size == 2 && it[0] > now && task != null && task.at != it[0] }
    val lead = if (task != null) RowLead.Ring(RingState.Task) else RowLead.Icon(icon)
    val open = { if (waits) does.need(line.key) else task?.let(does.task) ?: Unit }
    ItemRow(line.title, open, lead, line = line.why.ifEmpty { null }, wraps = true)
    if (slot != null && task != null) {
        val keep = { does.keep(task, slot[0] to slot[1]) }
        Button("Keep ${clock(slot[0])} for it", keep, Modifier.padding(start = RowText), size = ButtonSize.Sm)
    }
}
