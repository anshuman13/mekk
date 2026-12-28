package no.pradhan.agentview.nativeapp.chat.composer

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.CodeBlock
import io.github.anshuman13.tilework.RadioMark
import io.github.anshuman13.tilework.Rest
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.TickMark
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.resting
import no.pradhan.agentview.nativeapp.app.away.AnswerWait
import no.pradhan.agentview.nativeapp.app.away.rememberAnswerWait
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.sendReplies
import no.pradhan.agentview.nativeapp.chat.later.LaterSheet
import no.pradhan.agentview.nativeapp.net.Ask
import no.pradhan.agentview.nativeapp.net.AskOption
import no.pradhan.agentview.nativeapp.net.Pending

// The answers so far, and why they did not arrive.
private class Asked(private val q: Pending.Question, private val hub: Hub) {
    var half by mutableStateOf(kept())
        private set
    val failed get() = hub.answers.wrong(q.id)
    val last get() = half.step + 1 >= q.questions.size
    val label get() = if (!last) "Next" else if (failed != null) "Retry" else "Send"

    // One kept by an app that still had Something else there goes on without it.
    private fun kept() = hub.keptReplies.get(q, q.questions.size).let { h ->
        h.copy(replies = h.replies.zip(q.questions) { r, ask -> r.copy(other = r.other && ask.hasOther) })
    }

    fun reply(r: Reply) = keep(half.copy(replies = half.replies.toMutableList().also { it[half.step] = r }))

    // Where you pick one, the pick leads to the next question. Picked before, it stays.
    fun pick(r: Reply, ask: Ask) {
        val leads = !ask.multiSelect && !last
        if (!leads || r.picked.isNotEmpty()) reply(r)
        if (leads) keep(half.copy(step = half.step + 1))
    }

    // A pick goes on by itself, except on the last of several, where Send sends them all.
    fun waitsForGo(ask: Ask) = ask.multiSelect || ask.options.isEmpty() || last || half.replies[half.step].other

    fun back() = keep(half.copy(step = half.step - 1))

    fun goOn(chat: String?) = if (last) send(chat) else keep(half.copy(step = half.step + 1))

    private fun keep(next: Half) {
        half = next
        hub.keptReplies.set(q, next)
    }

    private fun send(chat: String?) {
        hub.sendReplies(q, half.replies, chat)
    }
}

// The questions of one request, one at a time. The answers go out together with the last one, and are kept until they
// have arrived.
@Composable
internal fun QuestionAsk(q: Pending.Question, hub: Hub) {
    val asked = remember(q.id) { Asked(q, hub) }
    val chat = LocalCardChat.current?.id
    val (step, replies) = asked.half
    val ask = q.questions.getOrNull(step) ?: return
    val total = q.questions.size
    val wait = rememberAnswerWait(hub).takeIf { asked.last }
    val ready = replies[step].ready(ask) && wait == null
    val next = { if (ready) asked.goOn(chat) }
    var later by remember(q.id) { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
        asked.failed?.let { KeptNote(notSent(it)) }
        // The next question comes up in the same place.
        Rest(step) {
            AskFrame(ask.question, meta = if (total > 1) "${step + 1} of $total" else "") {
                key(step) { Choices(ask, replies[step], next, asked::reply, asked::pick) }
                val go = Go(asked.label, ready, next).takeIf { ready || asked.waitsForGo(ask) }
                Foot(go, { later = true }, onBack = if (step > 0) asked::back else null)
                AnswerWait(wait)
            }
        }
    }
    if (later) LaterSheet(q, hub) { later = false }
}

// The answer did not arrive, over the card that still has it.
@Composable
private fun KeptNote(text: String) = Text(
    text,
    Modifier.fillMaxWidth().clip(RoundedCornerShape(Tokens.radiusLg)).background(palette.sunken)
        .padding(horizontal = Tokens.sp8, vertical = Tokens.sp6),
    style = Type.subheadline,
    color = palette.fg
)

// Later is on the first question only; Back leads to it.
@Composable
private fun Foot(go: Go?, onLater: () -> Unit, onBack: (() -> Unit)?) =
    Row(horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
        val part = Modifier.weight(1f)
        val (other, act) = if (onBack != null) "Back" to onBack else "Later" to onLater
        Button(other, act, part, size = ButtonSize.Lg, fill = true)
        go?.let { Button(it.label, it.act, part, ButtonVariant.Filled, ButtonSize.Lg, enabled = it.ready, fill = true) }
    }

private class Go(val label: String, val ready: Boolean, val act: () -> Unit)

// The answers of a question. Where you pick one, Something else and its field are last. Without answers
// there is only the field.
@Composable
private fun Choices(
    ask: Ask,
    reply: Reply,
    onSend: () -> Unit,
    onReply: (Reply) -> Unit,
    onPick: (Reply, Ask) -> Unit
) {
    // Only a tap on Something else brings up the keyboard.
    var tapped by remember { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(Tokens.sp6)) {
        if (ask.options.isNotEmpty()) {
            Rows(ask, reply, { onPick(it, ask) }) {
                tapped = true
                onReply(reply.pickOther(ask.multiSelect))
            }
        }
        if (reply.other || ask.options.isEmpty()) {
            AnswerField(reply.typed, tapped, onSend) { onReply(reply.copy(typed = it)) }
        }
    }
}

@Composable
private fun Rows(ask: Ask, reply: Reply, onReply: (Reply) -> Unit, onOther: () -> Unit) {
    val multi = ask.multiSelect
    val card = Modifier.fillMaxWidth().clip(RoundedCornerShape(Tokens.radiusSheet)).background(palette.groupCard)
    Column(if (multi) card else card.selectableGroup()) {
        for (o in ask.options) PickRow(o, multi, o.label in reply.picked) { onReply(reply.pick(o.label, multi)) }
        if (ask.hasOther) PickRow(AskOption("Something else"), multi, reply.other, onOther)
    }
}

// Send on the keyboard goes on like the button.
@Composable
private fun AnswerField(text: String, focused: Boolean, onSend: () -> Unit, onText: (String) -> Unit) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { if (focused) focus.requestFocus() }
    TextField(
        text,
        onText,
        Modifier.focusRequester(focus),
        placeholder = "Write your answer",
        keyboardOptions = KeyboardOptions(KeyboardCapitalization.Sentences, imeAction = ImeAction.Send),
        keyboardActions = KeyboardActions(onSend = { onSend() })
    )
}

// One answer: a circle where you pick one, a box where you may pick several. The whole row picks it.
@Composable
internal fun PickRow(option: AskOption, multi: Boolean, on: Boolean, onPick: () -> Unit) {
    val takes = !resting
    val tap = if (multi) {
        Modifier.toggleable(on, takes, Role.Checkbox, onValueChange = { onPick() })
    } else {
        Modifier.selectable(on, takes, Role.RadioButton, onClick = onPick)
    }
    Row(
        Modifier.fillMaxWidth().heightIn(min = Tokens.touch).background(if (on) palette.selected else Color.Transparent)
            .then(tap).padding(horizontal = Tokens.sp7, vertical = Tokens.sp5),
        horizontalArrangement = Arrangement.spacedBy(Tokens.sp6),
        verticalAlignment = if (option.preview.isNullOrEmpty()) Alignment.CenterVertically else Alignment.Top
    ) {
        if (multi) TickMark(on) else RadioMark(on)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Tokens.gapXs)) {
            Text(option.label, style = Type.body.copy(fontWeight = FontWeight.Medium), color = palette.fg)
            if (option.description.isNotEmpty()) Desc(option.description)
            option.preview?.takeIf { it.isNotEmpty() }?.let { Preview(it) }
        }
    }
}

@Composable
private fun Preview(text: String) =
    Column(Modifier.heightIn(max = Tokens.scrollMid).verticalScroll(rememberScrollState())) { CodeBlock(text) }
