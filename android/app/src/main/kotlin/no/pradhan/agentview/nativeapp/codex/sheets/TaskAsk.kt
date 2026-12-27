package no.pradhan.agentview.nativeapp.codex.sheets

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.codex.ClosedByCodex
import no.pradhan.agentview.nativeapp.codex.ReplyEdit
import no.pradhan.agentview.nativeapp.codex.ReplyPlace
import no.pradhan.agentview.nativeapp.codex.Sending
import no.pradhan.agentview.nativeapp.codex.closedByCodex
import no.pradhan.agentview.nativeapp.codex.decides
import no.pradhan.agentview.nativeapp.codex.maybeDone
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.meetings.safeHref
import no.pradhan.agentview.nativeapp.codex.needs.ReplyPart
import no.pradhan.agentview.nativeapp.codex.needs.stampOf
import no.pradhan.agentview.nativeapp.codex.notDonePatch
import no.pradhan.agentview.nativeapp.codex.overview.askPerson
import no.pradhan.agentview.nativeapp.codex.overview.askPlace
import no.pradhan.agentview.nativeapp.codex.overview.asked
import no.pradhan.agentview.nativeapp.codex.rememberReply
import no.pradhan.agentview.nativeapp.codex.replyPlace
import no.pradhan.agentview.nativeapp.codex.sendingLine
import no.pradhan.agentview.nativeapp.codex.tasks.fromLabel
import no.pradhan.agentview.nativeapp.codex.tasks.isClosed
import no.pradhan.agentview.nativeapp.codex.tasks.madeOf
import no.pradhan.agentview.nativeapp.codex.tasks.noteOf
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.codex.tasks.trailOf
import no.pradhan.agentview.nativeapp.codex.toAsk
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.WordsBox
import no.pradhan.agentview.nativeapp.codex.Row as HubRow

// On a task's page: why Mordin closed it, who asked for it with the reply to send, and what happened.

// That Mordin thinks it is done, or the words he closed it on.
@Composable
internal fun Verdict(c: TaskCtx) {
    val row = c.row
    if (isClosed(row)) return Proof(closedByCodex(row.tags, row.text))
    val maybe = maybeDone(row.tags, row.text) ?: return
    Row(InPage, verticalAlignment = Alignment.CenterVertically) {
        Text("This may be done already", Modifier.weight(1f), style = Type.body, color = palette.fgMuted)
        if (!c.hub.readOnly) Button("Not done", { notDone(c) }, variant = ButtonVariant.Raised, size = ButtonSize.Sm)
    }
    Proof(maybe)
}

private fun notDone(c: TaskCtx) {
    c.draft.save()
    c.actions.notDone(c.latest)
    c.draft.text.rewritten { notDonePatch(null, it)["text"] as String }
}

// The words a verdict stands on, with the way to where they were said.
@Composable
private fun Proof(closed: ClosedByCodex?) {
    val uri = LocalUriHandler.current
    val url = safeHref(closed?.url)
    val reason = closed?.reason.orEmpty()
    if (reason.isEmpty() && url == null) return
    val open = if (url == null) Modifier else Modifier.clickable(onClickLabel = "Open") { uri.openUri(url) }
    WordsBox("Mordin", if (url == null) "" else "tap to open where it was said", open) {
        Text(reason.ifEmpty { "Done, by what was said" }, style = Type.body, color = palette.fg)
    }
}

// The message of who asked, and the reply to change before it goes.
@Composable
internal fun AskedBy(c: TaskCtx) {
    val row = c.row
    if (!asked(row)) return
    GroupName("Asked by", first = true)
    val place = askPlace(row).let { if (it == "DM") "Direct message" else it }
    val at = madeOf(row)?.let { stampOf(it, c.now) }
    WordsBox(askPerson(row), listOf(place, at.orEmpty()).filter { it.isNotEmpty() }.joinToString(", ")) {
        if (noteOf(c.draft.text.typed).isEmpty()) {
            Text(taskTitle(row), style = Type.body, color = palette.fg)
        } else {
            TaskNote(c, Modifier)
        }
    }
    if (isClosed(row) || c.hub.readOnly) return
    val reply = rememberReply(c.hub, row)
    ReplyPart(c.hub, row, reply) { ReplyButtons(c, reply) }
    if (reply.picked(row) == null && !reply.editing && reply.sending == null) WriteReply(c, reply)
}

@Composable
private fun WriteReply(c: TaskCtx, reply: ReplyEdit) {
    val uri = LocalUriHandler.current
    val place = replyPlace(c.row)
    if (place == ReplyPlace.None) return
    Button("Write a reply", {
        if (place == ReplyPlace.Here) reply.edit("") else safeHref(c.row.sourceUrl)?.let(uri::openUri)
    }, Modifier.padding(horizontal = Tokens.headPad), ButtonVariant.Raised)
}

@Composable
private fun ReplyButtons(c: TaskCtx, reply: ReplyEdit) =
    Row(horizontalArrangement = Arrangement.spacedBy(Tokens.sp4), verticalAlignment = Alignment.CenterVertically) {
        val sending = reply.sending
        if (sending is Sending.Waits) Button("Undo", reply::undo, variant = ButtonVariant.Raised)
        if (sending != null) {
            Text(sendingLine(sending), style = Type.subheadline, color = palette.fgMuted)
        } else {
            ChangeButtons(c, reply)
            SendButton(c, reply)
        }
    }

@Composable
private fun RowScope.ChangeButtons(c: TaskCtx, reply: ReplyEdit) {
    val row = c.row
    val on = !reply.busy
    if (reply.editing) {
        return Button("Cancel", { reply.cancel(row.draft) }, variant = ButtonVariant.Raised, enabled = on)
    }
    Button("Change", { reply.edit(reply.text(row)) }, variant = ButtonVariant.Raised, enabled = on)
    reply.toAsk(row)?.let { first ->
        Button(first.label, { reply.ask(c.replies, row) }, variant = ButtonVariant.Raised, enabled = on)
    }
}

@Composable
private fun SendButton(c: TaskCtx, reply: ReplyEdit) {
    // This draft assumes what you would decide, so it is not the button to press without reading.
    val look = if (decides(c.row) && !reply.editing) ButtonVariant.Raised else ButtonVariant.Filled
    val on = !reply.busy && reply.text(c.row).isNotBlank()
    val label = if (reply.failed == null) "Send" else "Send again"
    // One that did not go out goes the same way again: a question as a question.
    val send = { if (reply.failed == null) reply.send(c.replies, c.row) else reply.again(c.replies, c.row) }
    Button(label, send, variant = look, enabled = on)
}

// Where it came from, each move and how it ended.
@Composable
internal fun TaskActivity(c: TaskCtx) {
    val row = c.row
    val lines = buildList {
        val from = fromLabel(row, c.to.meeting?.let(::meetingTitle))
        val found = from?.let { "Mordin found it in ${foundIn(it)}" } ?: "You wrote it"
        add((madeOf(row)?.let { stampOf(it, c.now) }).orEmpty() to found)
        trailOf(row, taskTitle(row), c.now)?.rows?.let(::addAll)
        if (isClosed(row)) add(stampOf(row.statusTime, c.now) to closedWords(row))
        if ("keep-open" in row.tags.orEmpty().split(" ")) add("" to "Mordin will not close it by himself again")
    }
    GroupName("Activity", first = true)
    lines.forEachIndexed { i, (at, says) ->
        val open = c.to.source?.open?.takeIf { i == 0 }
        ActivityRow(says, at, open)
    }
}

private fun foundIn(from: String) = from.replaceFirst(
    "Chat with",
    "your chat with"
).replaceFirst("Mail from", "a mail from")

private fun closedWords(row: HubRow) = when {
    closedByCodex(row.tags, row.text) != null -> "Mordin closed it"
    row.status == "done" -> "You finished it"
    else -> "You did not take it"
}

@Composable
private fun ActivityRow(says: String, at: String, onOpen: (() -> Unit)?) = Row(
    Modifier.fillMaxWidth().then(if (onOpen == null) Modifier else Modifier.clickable(onClick = onOpen))
        .padding(horizontal = Tokens.headPad, vertical = Tokens.sp4),
    Arrangement.spacedBy(Tokens.sp6),
    Alignment.CenterVertically
) {
    Box(Modifier.size(Tokens.dot).border(Tokens.hairline, palette.fgQuiet, CircleShape))
    val words = if (at.isEmpty()) says else "$says \u00b7 $at"
    Text(words, Modifier.weight(1f), style = Type.subheadline, color = palette.fgMuted)
}
