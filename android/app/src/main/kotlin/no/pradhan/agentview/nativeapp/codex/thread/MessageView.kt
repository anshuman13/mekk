package no.pradhan.agentview.nativeapp.codex.thread

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.rowProfile
import no.pradhan.agentview.nativeapp.codex.tasks.listedWhere
import no.pradhan.agentview.nativeapp.codex.tasks.taskRing
import no.pradhan.agentview.nativeapp.codex.told.TELL
import no.pradhan.agentview.nativeapp.codex.told.holds
import no.pradhan.agentview.nativeapp.codex.told.toldAnswer
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RingState
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.StateRing
import no.pradhan.agentview.nativeapp.codex.Row as HubRow

private const val BUBBLE_WIDTH = 0.85f
private const val BUBBLE_FILL = 0.05f
private val ROW_CARDS = listOf(JOB, ROUTINE, ROUTINE_RUN)

// What is taken back: a typed task off the list and on it again, where gone has the messages of those that were just
// taken off, and a question that was not sent yet.
class TakeBack(
    val gone: Map<String, Message>,
    val task: (Message, off: Boolean) -> Unit,
    val question: (HubRow) -> Unit
)

// What the thread's rows and buttons do. busy: a question runs, so no other is asked again meanwhile.
class ThreadDoes(
    val ops: ThreadOps,
    val busy: Boolean,
    val open: (Opens) -> Unit,
    val take: TakeBack,
    val onChat: (HubRow) -> Unit,
    val onBrief: () -> Unit,
    val cards: RowCardDoes
)

// The day over its first message.
@Composable
private fun DayLine(text: String) = Text(
    text,
    Modifier.fillMaxWidth().padding(top = Tokens.sp6).semantics { heading() },
    style = Type.callout.copy(fontWeight = FontWeight.SemiBold),
    color = palette.fgQuiet
)

// Mordin's own words.
@Composable
private fun SayText(text: String) =
    Text(text, Modifier.fillMaxWidth().padding(end = Tokens.sp12), style = Type.body, color = palette.fg)

// What happened, on one line, with what can be done about it.
@Composable
private fun EventLine(
    icon: String?,
    text: String,
    ink: Color = palette.fgMuted,
    onOpen: (() -> Unit)? = null,
    actions: @Composable () -> Unit = {}
) = Row(
    Modifier.fillMaxWidth().heightIn(min = Tokens.touch)
        .then(if (onOpen == null) Modifier else Modifier.clickable(onClick = onOpen)),
    Arrangement.spacedBy(Tokens.sp4),
    Alignment.CenterVertically
) {
    if (icon != null) TileworkIcon(icon, null, Tokens.iconSm, tint = ink)
    Text(text, Modifier.weight(1f), style = Type.body, color = palette.fgMuted)
    actions()
}

// What stands under something you told Mordin.
@Composable
private fun ToldView(row: HubRow, does: ThreadDoes) = Column {
    SayText(toldAnswer(row))
    if (holds(row)) {
        EventLine(null, "See what I told you", onOpen = { does.open(Opens.Told) }) {
            TextAction("Undo") { does.ops.untell(row) }
        }
    }
}

// all: work and personal are shown together, so an answer says when it was asked as personal.
@Composable
internal fun MessageView(m: Message, st: CodexState, now: Long, all: Boolean, does: ThreadDoes) = Column(
    Modifier.fillMaxWidth().padding(horizontal = Tokens.listPad),
    verticalArrangement = Arrangement.spacedBy(Tokens.sp4)
) {
    if (m.opensDay) DayLine(dayOf(m.at, now))
    when {
        m.greets -> Greeting(does.onBrief)
        m.row.str("kind") == TELL -> {
            Asked(m.row.text.orEmpty())
            ToldView(m.row, does)
        }
        m.task != null -> AddedTask(m, m.task, now, does)
        m.row.str("kind") in ROW_CARDS -> {
            if (m.row.str("kind") != ROUTINE_RUN) Asked(m.row.text.orEmpty())
            RowCardView(m.row, st, now, does.cards)
        }
        else -> {
            Asked(m.row.text.orEmpty())
            ReplyView(m.row, st, now, does)
        }
    }
    val side = rowProfile(m.profile)
    if (all && side != null) Text(side, style = Type.meta, color = palette.fgMuted)
}

// How today opens when it has a morning brief.
@Composable
private fun Greeting(onBrief: () -> Unit) = Column {
    SayText("Good morning.")
    ItemRow("Morning brief", onBrief, RowLead.Icon("home"), low = true)
}

@Composable
private fun Asked(text: String) =
    BoxWithConstraints(Modifier.fillMaxWidth().padding(top = Tokens.sp4), contentAlignment = Alignment.CenterEnd) {
        Text(
            text,
            Modifier.widthIn(max = maxWidth * BUBBLE_WIDTH).clip(RoundedCornerShape(Tokens.radiusLg))
                .background(
                    palette.fg.copy(alpha = BUBBLE_FILL)
                ).padding(horizontal = Tokens.sp8, vertical = Tokens.sp6),
            style = Type.body,
            color = palette.fg
        )
    }

@Composable
private fun ReplyView(row: HubRow, st: CodexState, now: Long, does: ThreadDoes) {
    val again: @Composable (String) -> Unit = { label ->
        if (!does.busy) TextAction(label) { does.ops.askAgain(row) }
    }
    when (val reply = replyOf(row, st.reached, now)) {
        is Reply.Working -> Working(reply.step)
        is Reply.Waits -> EventLine("clock", reply.text)
        Reply.NotSent -> EventLine("clock", NOT_SENT) { TextAction("Take it back") { does.take.question(row) } }
        is Reply.Answer -> Column {
            Answer(reply.text) { does.onChat(row) }
            reply.note?.let { Text(it, style = Type.meta, color = palette.fgMuted) }
            Sources(sourceRows(row, st, now), does.open)
        }
        is Reply.Failed -> EventLine("error", reply.why, palette.err) { again("Try again") }
        Reply.Stopped -> EventLine("circle-slash", "Stopped") { again("Go on") }
    }
}

@Composable
private fun Working(step: String) = Row(
    Modifier.semantics { liveRegion = LiveRegionMode.Polite },
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp6),
    verticalAlignment = Alignment.CenterVertically
) {
    StateRing(RingState.Working)
    Text(step, style = Type.body, color = palette.fgMuted)
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Answer(text: String, onChat: () -> Unit) = Box {
    var menu by remember { mutableStateOf(false) }
    val haptic = LocalHapticFeedback.current
    val copy = rememberCopyText()
    Text(
        text,
        Modifier.fillMaxWidth().combinedClickable(onLongClickLabel = "More", onLongClick = {
            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
            menu = true
        }, onClick = {}).padding(end = Tokens.sp12),
        style = Type.body,
        color = palette.fg
    )
    Menu(menu, { menu = false }) {
        MenuItem("Copy", "copy", {
            menu = false
            copy(text, "Answer")
        })
        MenuItem("Open as chat", "comment-discussion", {
            menu = false
            onChat()
        })
    }
}

// What an answer rests on.
@Composable
internal fun Sources(rows: List<SourceRow>, onOpen: (Opens) -> Unit) = rows.forEach { s ->
    val lead = if (s.opens is Opens.Task) RowLead.Ring(taskRing(s.opens.row)) else RowLead.Icon(s.icon)
    ItemRow(s.title, { onOpen(s.opens) }, lead, line = s.line, low = true)
}

// Where the task went. Once it is taken off again it can be put back until the page is left.
@Composable
private fun AddedTask(m: Message, task: HubRow, now: Long, does: ThreadDoes) {
    // A card from before the words were kept has none.
    m.row.text?.let { Asked(it) }
    if (m.key in does.take.gone) {
        return EventLine(null, "Taken off your list") { TextAction("Put it back") { does.take.task(m, false) } }
    }
    EventLine("check", listedWhere(task, now), palette.ok, { does.open(Opens.Task(task)) }) {
        if (canUndo(m, now)) TextAction("Undo") { does.take.task(m, true) }
    }
}

@Composable
internal fun TextAction(label: String, onClick: () -> Unit) = Text(
    label,
    Modifier.clickable(role = Role.Button, onClick = onClick).heightIn(min = Tokens.touch).wrapContentHeight()
        .padding(start = Tokens.sp8),
    style = Type.callout,
    color = palette.fg
)
