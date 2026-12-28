package no.pradhan.agentview.nativeapp.codex.today

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.MenuEntry
import io.github.anshuman13.tilework.MoreButton
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.plural
import kotlinx.coroutines.delay
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.Sending
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayEnd
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.hourOf
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.meetings.joinLink
import no.pradhan.agentview.nativeapp.codex.meetings.meetings
import no.pradhan.agentview.nativeapp.codex.needs.NeedLine
import no.pradhan.agentview.nativeapp.codex.needs.UndoLine
import no.pradhan.agentview.nativeapp.codex.overview.DayEntry
import no.pradhan.agentview.nativeapp.codex.overview.allDay
import no.pradhan.agentview.nativeapp.codex.overview.comingMeetings
import no.pradhan.agentview.nativeapp.codex.same.countWord
import no.pradhan.agentview.nativeapp.codex.same.goesLine
import no.pradhan.agentview.nativeapp.codex.sendingLine
import no.pradhan.agentview.nativeapp.codex.sendingTitle
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.ops.pulls.openPull
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.openLink
import no.pradhan.agentview.nativeapp.codex.Row as HubRow

private const val MORNING_ENDS = 11
private const val EVENING = 16
private const val SOON_MS = 10 * MINUTE_MS
private const val REST_MS = 500L
private const val POINTS = 3
private const val LINES = 3

private val card = Modifier.fillMaxWidth().clip(RoundedCornerShape(Tokens.radiusLg))

// "Morning. Two things need you."
internal fun opening(n: Int, more: Boolean, now: Long): String {
    val hello = if (hourOf(now) < MORNING_ENDS) "Morning. " else ""
    val need = when {
        n == 1 -> "One thing needs you."
        more -> "${capital(countWord(n))} things need you first."
        else -> "${capital(countWord(n))} things need you."
    }
    return hello + need
}

private fun capital(s: String) = s.replaceFirstChar { it.uppercase() }

@Composable
internal fun Says(words: String) = Text(
    words,
    Modifier.clip(RoundedCornerShape(Tokens.radiusLg)).background(palette.sunken)
        .padding(horizontal = Tokens.sp16, vertical = Tokens.sp8),
    style = Type.body,
    color = palette.fgStrong
)

// The meeting that is about to start or just did. The others are on Meetings.
internal fun soonOf(st: CodexState, profile: String?, now: Long): HubRow? =
    comingMeetings(st.meetings, profile, now - SOON_MS).filterNot(::allDay).firstOrNull {
        (it.startsAt ?: 0L) - now in -SOON_MS..SOON_MS
    }

@Composable
internal fun SoonMeeting(m: HubRow, now: Long, links: TodayLinks) {
    val browse = openLink()
    val left = ((m.startsAt ?: now) - now + MINUTE_MS - 1) / MINUTE_MS
    val name = meetingTitle(m)
    val points = m.str("agenda").orEmpty().lines().mapNotNull { l ->
        l.trim().takeIf { it.startsWith("- [ ]") }?.removePrefix("- [ ]")?.trim()
    }.take(POINTS)
    Says(if (left > 0) "$name starts in ${plural(left.toInt(), "minute")}." else "$name has started.")
    Column(card.background(palette.groupCard)) {
        Part("calendar", name, clock(m.startsAt ?: now), onOpen = { links.meeting(m) }) {
            joinLink(m)?.let { Button("Join", { browse(it) }, variant = ButtonVariant.Filled, size = ButtonSize.Sm) }
        }
        points.forEach {
            val at = Modifier.padding(start = Tokens.icon + Tokens.sp12, bottom = Tokens.sp12)
            Text(it, Modifier.padding(horizontal = Tokens.sp16).then(at), style = Type.subheadline, color = palette.fg)
        }
    }
}

// Replies on their way out, each until its Undo is over.
@Composable
internal fun GoingOut(hub: Hub, st: CodexState, actions: TaskActions) {
    val (same, wait) = hub.replies.same to hub.replies.wait
    same.waiting().forEach {
        UndoLine(goesLine(it, wait), { same.undo(it) { row, kept -> actions.edit(row, mapOf("same_ask" to kept)) } })
    }
    st.items.filter { it.key in wait.held }.forEach { row ->
        val step = wait.of(row.key) ?: return@forEach
        val line = "${sendingTitle(step, row)}. ${sendingLine(step)}"
        if (step is Sending.Waits) {
            UndoLine(line, { wait.undo(row.key) })
        } else {
            Text(line, style = Type.body, color = palette.fgMuted)
        }
    }
}

@Composable
internal fun Blocks(hub: Hub, blocks: List<Block>, acts: HomeActs, links: TodayLinks) {
    val keys = blocks.flatMap { b -> b.things.map { it.key } }
    // A press on what just moved up would answer another one.
    var rested by remember(keys) { mutableStateOf(false) }
    LaunchedEffect(keys) {
        delay(REST_MS)
        rested = true
    }
    val does = PartDoes(hub, acts, links, rested && !hub.readOnly, keys.firstOrNull())
    // Things on their own share a card.
    val cards = blocks.fold(emptyList<List<Block>>()) { all, b ->
        val last = all.lastOrNull()
        if (b.matter == null && last != null && last.last().matter == null) {
            all.dropLast(1).plusElement(last + b)
        } else {
            all.plusElement(listOf(b))
        }
    }
    cards.forEach { of ->
        Column(card.background(palette.groupCard)) {
            of.first().matter?.let { MatterHead(hub, it, acts.tasks) }
            val things = of.flatMap { it.things }
            things.forEachIndexed { i, t ->
                ThingPart(t, does)
                if (i < things.lastIndex) {
                    Box(Modifier.fillMaxWidth().height(Tokens.hairline).background(palette.borderCard))
                }
            }
        }
    }
}

// Things that belong together, under what the matter is.
@Composable
private fun MatterHead(hub: Hub, m: Matter, tasks: TaskActions) = Row(
    Modifier.fillMaxWidth().padding(start = Tokens.sp16, top = Tokens.sp12, end = Tokens.sp4),
    verticalAlignment = Alignment.Top
) {
    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Tokens.sp2)) {
        Text(m.title, style = Type.headline, color = palette.fgStrong)
        if (m.why.isNotEmpty()) Text(m.why, style = Type.subheadline, color = palette.fgMuted)
    }
    MoreButton { close ->
        MenuEntry("These don't belong together", "close", onClick = {
            close()
            takenApart(hub.codex.state.value.briefs, m)?.let { (row, rows) ->
                val before = row.str("rows")
                if (tasks.edit(row, mapOf("rows" to rows))) {
                    tasks.undoable("They stand on their own now") { tasks.edit(row, mapOf("rows" to before)) }
                }
            }
        })
    }
}

private class PartDoes(
    val hub: Hub,
    val acts: HomeActs,
    val links: TodayLinks,
    val ready: Boolean,
    val first: String?
) {
    fun open(n: NeedLine) = when (n) {
        is NeedLine.Pull -> hub.openPull(n.pull)
        is NeedLine.Card -> links.need(n.key)
        is NeedLine.Task -> links.row(n.row)
    }

    // What is read here in full goes out as it is, after the seconds for Undo.
    fun send(row: HubRow) {
        val text = row.draft.orEmpty()
        if (!acts.replies.allowed() || text.isBlank()) return
        hub.replies.wait.start(row) { done -> acts.replies.send(row, text, edited = false, done = done) }
    }
}

@Composable
private fun ThingPart(n: NeedLine, does: PartDoes) {
    val send = (n as? NeedLine.Card)?.send
    val ink = when {
        n is NeedLine.Pull -> palette.ok
        (n as? NeedLine.Card)?.fault == true -> palette.err
        else -> palette.fgMuted
    }
    // Only the first thing on the page asks for a press.
    val look = if (n.key == does.first) ButtonVariant.Filled else ButtonVariant.Raised
    val label = when {
        send != null -> "Send"
        n.key.startsWith("chat:") -> "Answer"
        else -> "Open"
    }
    val press = { if (send != null) does.send(send) else does.open(n) }
    val quote = send?.draft?.let { "\u201c$it\u201d" }
    // The reply is read here, so nothing has to say that it is ready.
    val line = if (quote == null) n.line else n.line.replace(", a reply is ready", "")
    val on = does.ready || send == null && does.hub.readOnly
    Part(n.icon, n.title, line, { does.open(n) }, quote = quote, ink = ink) {
        Button(label, press, variant = look, size = ButtonSize.Sm, enabled = on)
    }
}

// One line of a card: what it is, what goes with it, and its button.
@Composable
private fun Part(
    icon: String,
    title: String,
    line: String,
    onOpen: () -> Unit,
    quote: String? = null,
    ink: Color = palette.fgMuted,
    button: @Composable () -> Unit
) = Row(
    Modifier.fillMaxWidth().clickable(onClick = onOpen).padding(horizontal = Tokens.sp16, vertical = Tokens.sp12),
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp12),
    verticalAlignment = Alignment.CenterVertically
) {
    TileworkIcon(icon, null, Tokens.icon, tint = ink)
    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Tokens.sp2)) {
        Text(title, style = Type.body.copy(fontWeight = FontWeight.Medium), color = palette.fgStrong)
        if (line.isNotEmpty()) Text(line, style = Type.subheadline, color = palette.fgMuted)
        if (quote != null) Text(quote, style = Type.callout, color = palette.fg)
    }
    button()
}

@Composable
private fun Fold(words: String, content: @Composable () -> Unit) {
    var open by rememberSaveable { mutableStateOf(false) }
    Column {
        Row(
            Modifier.fillMaxWidth().clickable { open = !open }.heightIn(min = Tokens.touch)
                .padding(horizontal = Tokens.sp16),
            horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(words, style = Type.body, color = palette.fgMuted)
            TileworkIcon(if (open) "chevron-down" else "chevron-right", null, Tokens.icon, tint = palette.fgMuted)
        }
        if (open) content()
    }
}

@Composable
internal fun RestLine(hub: Hub, rest: List<NeedLine>, links: TodayLinks) {
    if (rest.isEmpty()) return
    Fold("${capital(countWord(rest.size))} more can wait") {
        rest.forEach { n ->
            val open = {
                when (n) {
                    is NeedLine.Pull -> hub.openPull(n.pull)
                    is NeedLine.Card -> links.need(n.key)
                    is NeedLine.Task -> links.row(n.row)
                }
            }
            ItemRow(n.title, open, RowLead.Icon(n.icon), low = true)
        }
    }
}

@Composable
internal fun TasksLine(tasks: List<DayEntry>, now: Long, content: @Composable () -> Unit) {
    if (tasks.isEmpty()) return
    val late = tasks.count { it.at < dayStart(now) }
    val words = "${plural(tasks.size, "task")} for today"
    Fold(if (late > 0) "$words, $late late" else words, content)
}

// Nothing waits. In the evening it says what the day came to.
@Composable
internal fun Calm(st: CodexState, now: Long) {
    val (done, next) = remember(st.items, now / MINUTE_MS) {
        val open = st.items.filter { !it.deleted }
        val done = open.filter { it.status == "done" && (it.times["status"] ?: 0L) >= dayStart(now) }
        val next = open.filter { it.status == "open" && (it.at ?: 0L) in dayEnd(now) until dayEnd(dayEnd(now)) }
        done.sortedByDescending { it.times["status"] }.take(LINES).map(::taskTitle) to next.take(LINES).map(::taskTitle)
    }
    if (hourOf(now) < EVENING || done.isEmpty() && next.isEmpty()) {
        return Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            Text("Nothing needs you", style = Type.pageTitle, color = palette.fgStrong)
            Text("Mordin says so when something does", style = Type.body, color = palette.fgMuted)
        }
    }
    Says("That was the day. Nothing is left that needs you.")
    Column(
        card.background(palette.groupCard).padding(Tokens.sp16),
        verticalArrangement = Arrangement.spacedBy(Tokens.sp16)
    ) {
        Titles("Done today", done)
        Titles("Tomorrow", next)
    }
}

@Composable
private fun Titles(name: String, titles: List<String>) {
    if (titles.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
        Text(name, style = Type.footnote, color = palette.fgMuted)
        titles.forEach { Text(it, style = Type.body, color = palette.fgStrong) }
    }
}
