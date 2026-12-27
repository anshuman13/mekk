package no.pradhan.agentview.nativeapp.codex.needs

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.FlowRowScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Panel
import io.github.anshuman13.tilework.Rest
import io.github.anshuman13.tilework.RowTime
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextDialog
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import no.pradhan.agentview.nativeapp.app.away.AnswerWait
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.AskFirst
import no.pradhan.agentview.nativeapp.codex.ReplyEdit
import no.pradhan.agentview.nativeapp.codex.ReplyWords
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.decides
import no.pradhan.agentview.nativeapp.codex.dueLabel
import no.pradhan.agentview.nativeapp.codex.overview.FullWait
import no.pradhan.agentview.nativeapp.codex.overview.Need
import no.pradhan.agentview.nativeapp.codex.tasks.OTHER_DAYS
import no.pradhan.agentview.nativeapp.codex.tasks.OldAnswer
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.net.LiveChat
import no.pradhan.agentview.nativeapp.net.asked
import no.pradhan.agentview.nativeapp.sessions.rowAsk
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RingState
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.SaidText
import no.pradhan.agentview.nativeapp.ui.SaysLine
import no.pradhan.agentview.nativeapp.ui.WordsBox
import no.pradhan.agentview.nativeapp.codex.Row as HubRow

// What stands between the words and the buttons: the answers of a question, what a permission would run, the actions of
// a meeting, and the reply.

@Composable
internal fun NeedBody(hub: Hub, card: Card, does: CardDoes, left: Set<String>, onTick: (String) -> Unit) {
    when (card) {
        is Card.After -> AfterBody(card, left, onTick)
        is Card.Old -> OldAnswers(card, does)
        is Card.Full -> card.full.waits.forEach { WaitRow(it) }
        is Card.Other -> card.chat.detail?.let { if (card.chat.code) CommandBox(it) else SaidText(it) }
        is Card.Broken -> hub.setup.failed?.takeIf { it.first == card.row.id }?.let {
            SaysLine(
                it.second,
                wrong = true
            )
        }
        is Card.Waits -> (card.need as? Need.Chat)?.chat?.let { ChatAnswers(hub, it, card, does) }
        is Card.Same, is Card.Unsure, is Card.Failed, is Card.Built -> Unit
    }
    AnswerWait(answerWaitOf(hub, card, buttonsOf(card, hub.readOnly)))
}

@Composable
private fun Answers(content: @Composable FlowRowScope.() -> Unit) = FlowRow(
    Modifier.fillMaxWidth().padding(horizontal = Tokens.headPad, vertical = Tokens.sp4),
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
    content = content
)

@Composable
private fun ChatAnswers(hub: Hub, chat: LiveChat, card: Card, does: CardDoes) {
    chat.rowAsk(hub.readOnly)?.let { CommandBox("${it.title}\n${it.subject}".trim()) }
    val pick = chat.pickOf(hub.readOnly) ?: return
    val off = answerWaitOf(hub, card, listOf(Press.Pick)) != null
    Rest(chat.asked?.id) {
        Answers {
            pick.options.forEach { o ->
                Button(o.label, { does.pick(chat, o.label) }, variant = ButtonVariant.Raised, enabled = !off)
            }
        }
    }
}

// What Allow would run.
@Composable
private fun CommandBox(text: String) = Panel(Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp4)) {
    val copy = rememberCopyText()
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(text, Modifier.weight(1f), style = Type.body.copy(fontFamily = FontFamily.Monospace), color = palette.fg)
        IconBtn("copy", "Copy", { copy(text, "Command") })
    }
}

@Composable
private fun OldAnswers(card: Card.Old, does: CardDoes) {
    var days by remember { mutableStateOf(false) }
    Answers {
        Button("Another day", { days = true }, variant = ButtonVariant.Raised)
        Button(Press.Drop.label, { does.press(Press.Drop, card) }, variant = ButtonVariant.Raised)
    }
    if (!days) return
    Sheet({ days = false }, "Which day?", padded = false) {
        OTHER_DAYS.forEach { s ->
            ListRow(s.label, onClick = {
                days = false
                does.answerOld(card.row, OldAnswer.Another(s))
            })
        }
    }
}

@Composable
private fun WaitRow(w: FullWait) {
    val at = w.since?.let { "since ${clock(it)}" } ?: w.due?.let { "due ${clock(it)}" }
    ListRow(w.what, trailing = { if (at != null) RowTime(at) })
}

// The actions of a meeting to tick, then what was decided and what it was about.
@Composable
private fun AfterBody(card: Card.After, left: Set<String>, onTick: (String) -> Unit) {
    val now = System.currentTimeMillis()
    val new = card.toAdd.map { it.key }.toSet()
    card.actions.forEach { r ->
        val at = if (r.key in new) r.at?.let { dueLabel(it, now) } else "Already in your tasks"
        val lead = if (r.key in new) RowLead.Tick(r.key !in left) else RowLead.Ring(RingState.Task)
        ItemRow(taskTitle(r), { if (r.key in new) onTick(r.key) }, lead, time = at)
    }
    val decided = decisionsOf(card.row)
    if (decided.isNotEmpty()) {
        GroupName("Decided", first = true)
        SaidText(decided.joinToString("\n") { "- $it" })
    }
    card.row.str("summary")?.ifBlank { null }?.let {
        GroupName("What it was about", first = true)
        SaidText(it)
    }
}

// The reply, which Change opens as a field. Mordin can change it too.
@Composable
internal fun ReplyPart(hub: Hub, row: HubRow, reply: ReplyEdit, foot: @Composable () -> Unit = {}) {
    val written = reply.picked(row) != null
    if (!written && !reply.editing && reply.sending == null) return
    val asked = reply.asking?.takeIf { reply.sending != null } ?: reply.askedInstead(row)
    val head = asked?.let { "Your question to ${it.who}" to "" } ?: ("Reply" to noteOf(hub, row, reply))
    // A tap on one that did not go out writes it on.
    val tap = if (reply.failed == null || reply.editing) Modifier else Modifier.clickable { reply.writeOn(row) }
    WordsBox(head.first, head.second, tap) {
        ReplyInside(row, reply, asked)
        if (reply.editing && written) LetChange(hub, row, reply)
        foot()
    }
}

@Composable
private fun ColumnScope.ReplyInside(row: HubRow, reply: ReplyEdit, asked: AskFirst?) {
    if (asked == null && reply.sending == null) return ReplyWords(reply, row)
    Text(asked?.question ?: reply.text(row), style = Type.body, color = palette.fg)
    if (reply.error.isNotEmpty()) Text(reply.error, style = Type.subheadline, color = palette.err)
}

// Who wrote it, or what became of it after you asked for a change.
private fun noteOf(hub: Hub, row: HubRow, reply: ReplyEdit) = hub.replies.change.line(row) ?: when {
    reply.editing || reply.picked(row) == null -> "yours"
    decides(row) -> "written by Mordin, you decide"
    else -> "written by Mordin"
}

@Composable
private fun LetChange(hub: Hub, row: HubRow, reply: ReplyEdit) {
    var says by remember { mutableStateOf(false) }
    Button("Ask Mordin to change it", { says = true }, variant = ButtonVariant.Raised, size = ButtonSize.Sm)
    if (!says) return
    TextDialog("What to change", "", "Change", { text ->
        says = false
        if (text.isNotBlank()) {
            hub.replies.change.write(OpenDraft(row, reply), text.trim()) { other ->
                if (other != null) hub.notify("Mordin could not change this draft.")
            }
        }
    }, { says = false })
}
