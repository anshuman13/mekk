package no.pradhan.agentview.nativeapp.chat.buildpage

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonsAcross
import io.github.anshuman13.tilework.InlineField
import io.github.anshuman13.tilework.Mono
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.Rest
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.resting
import kotlinx.serialization.json.JsonObject
import no.pradhan.agentview.nativeapp.app.answerAct
import no.pradhan.agentview.nativeapp.app.away.AnswerWait
import no.pradhan.agentview.nativeapp.app.away.rememberAnswerWait
import no.pradhan.agentview.nativeapp.app.hub.answer
import no.pradhan.agentview.nativeapp.app.hub.answerBuild
import no.pradhan.agentview.nativeapp.app.hub.permission
import no.pradhan.agentview.nativeapp.chat.composer.HeldLine
import no.pradhan.agentview.nativeapp.chat.composer.answeredLine
import no.pradhan.agentview.nativeapp.chat.composer.moreAfter
import no.pradhan.agentview.nativeapp.net.BuildActs
import no.pradhan.agentview.nativeapp.net.EngineBuild
import no.pradhan.agentview.nativeapp.net.Pending
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.select

@Composable
internal fun rememberAsks(page: BuildPage, build: EngineBuild): List<Question> {
    val pending by page.hub.store.state.select { it.pending }
    return remember(build, pending) { carded(build, pending) }
}

// The requests the page shows itself, which the chat's own cards leave out. The plan's page shows none.
@Composable
internal fun rememberCarded(page: BuildPage): Set<String> {
    val build = page.build
    if (page.onPlan || build == null) return emptySet()
    val asks = rememberAsks(page, build)
    return remember(asks) { asks.mapNotNull { it.request }.toSet() }
}

// A task can ask again with other words.
internal fun askKey(build: EngineBuild, q: Question) = q.request ?: "${build.id} ${q.n} ${q.needs.text}"

// The first of what waits for you, under what you just answered. from: names its task, which opens. later: how many
// cards of another kind come after the questions, and next is the first of them. given: the keys of those you just
// answered. inset: off where the page has its own edges.
@Composable
internal fun QuestionPanel(
    page: BuildPage,
    build: EngineBuild,
    asks: List<Question>,
    later: Int = 0,
    from: Boolean = false,
    inset: Boolean = true,
    given: List<String> = emptyList(),
    next: @Composable () -> Unit = {}
) {
    if (asks.isEmpty() && later == 0 && given.isEmpty()) return
    val (said, open) = asks.partition { page.hub.answers.of(askKey(build, it)) != null }
    val question = open.firstOrNull()
    // What you wrote is there again after an Undo.
    val kept = rememberSaveableStateHolder()
    UnderGiven(page, said.map { askKey(build, it) } + given, inset) {
        if (question == null) {
            next()
        } else {
            kept.SaveableStateProvider(askKey(build, question)) {
                First(page, build, question, moreAfter(open.size - 1 + later), from, inset)
            }
        }
    }
}

// The next card, under the lines of what you just answered. given: their keys.
@Composable
internal fun UnderGiven(page: BuildPage, given: List<String>, inset: Boolean = true, next: @Composable () -> Unit) {
    val answers = page.hub.answers
    val edge = if (inset) Modifier.padding(horizontal = Tokens.listPad) else Modifier
    Rest(given) {
        Column(Modifier.padding(bottom = Tokens.sp4)) {
            for (key in given) answers.of(key)?.let { HeldLine(it, { answers.undo(key) }, edge) }
            next()
        }
    }
}

@Composable
private fun First(
    page: BuildPage,
    build: EngineBuild,
    question: Question,
    after: String?,
    from: Boolean,
    inset: Boolean
) {
    val open = question.n?.takeIf { from }?.let { n -> { page.open(Body.Task, "$n") } }
    Rest(Unit) { AskPanel(page, build, question, rememberAnswering(page, build, question), after, open, inset) }
}

// A button that answers a question.
internal class Choice(val label: String, val run: (done: (Boolean) -> Unit) -> Unit)

// How a question is answered. two: with one of two buttons, the last one filled. Without them you press one of its
// answers or, with `own`, write one.
internal class Answering(
    val two: List<Choice> = emptyList(),
    val own: Boolean = false,
    val send: (text: String, done: (Boolean) -> Unit) -> Unit
)

@Composable
private fun rememberAnswering(page: BuildPage, build: EngineBuild, question: Question): Answering {
    val pending by page.hub.store.state.select { it.pending }
    val request = question.request
    val tell = { line: String, act: JsonObject ->
        page.hub.answerBuild(askKey(build, question), page.chat, build.id, line, act)
    }
    val send = { text: String ->
        if (request == null) {
            tell(answeredLine(listOf(text)), answerAct(question, text))
        } else {
            page.hub.answer(request, mapOf(question.needs.text to text), page.chat)
        }
    }
    val permission = pending.firstOrNull { it.id == request } as? Pending.Permission
    val n = question.n
    val two = when {
        question.step && n != null -> listOf(
            Choice("Skip") { tell("Skipped", BuildActs.setAside(n)) },
            Choice(AGAIN) { send(AGAIN) }
        )
        permission != null -> listOf(false, true).map { allow ->
            Choice(if (allow) "Allow" else "Deny") { page.hub.permission(permission, allow, chat = page.chat) }
        }
        else -> emptyList()
    }
    // The check command is one of two, so it takes no words of your own.
    return Answering(two, own = n != null) { text, _ -> send(text) }
}

private const val AGAIN = "Run it again"

// One question. read: what the page last read, until which the buttons rest once an answer is sent.
@Composable
internal fun AskPanel(
    page: BuildPage,
    read: Any,
    question: Question,
    how: Answering,
    after: String?,
    onFrom: (() -> Unit)?,
    inset: Boolean = true
) {
    var sending by remember(read) { mutableStateOf(false) }
    val wait = rememberAnswerWait(page.hub)
    val enabled = !sending && !page.hub.readOnly && !resting && wait == null
    val send = { run: (done: (Boolean) -> Unit) -> Unit ->
        sending = true
        run { taken -> if (!taken) sending = false }
    }
    // Text starts further in than a box of rows.
    val words = if (inset) Tokens.headPad else 0.dp
    val box = if (inset) Tokens.listPad else 0.dp
    Column(Modifier.padding(vertical = Tokens.sp4), Arrangement.spacedBy(Tokens.sp5)) {
        Asked(question, after, onFrom, words)
        Command(question.needs.command, box)
        if (how.two.isEmpty()) {
            Answers(question, how.own, enabled, box) { text -> send { done -> how.send(text, done) } }
        } else {
            Choices(how.two, enabled, box) { send(it.run) }
        }
        Box(Modifier.padding(horizontal = words)) { AnswerWait(wait) }
    }
}

@Composable
private fun Choices(two: List<Choice>, enabled: Boolean, edge: Dp, onPick: (Choice) -> Unit) =
    ButtonsAcross(Modifier.padding(horizontal = edge)) {
        two.forEachIndexed { i, choice ->
            FootButton(choice.label, { onPick(choice) }, filled = i == two.lastIndex, enabled = enabled)
        }
    }

@Composable
internal fun From(title: String, onOpen: () -> Unit) = Row(
    Modifier.clickable(onClickLabel = "Open the task", onClick = onOpen).padding(bottom = Tokens.sp2),
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp2),
    verticalAlignment = Alignment.CenterVertically
) {
    OneLine(title, Modifier.weight(1f, fill = false), style = Type.footnote, color = palette.fgMuted, inRow = true)
    TileworkIcon("chevron-right", null, Tokens.iconSm, tint = palette.fgMuted)
}

// after: how many come after it, or which one it is.
@Composable
private fun Asked(question: Question, after: String?, onFrom: (() -> Unit)?, edge: Dp) = Column(
    Modifier.padding(horizontal = edge)
) {
    if (onFrom != null) From(question.title, onFrom)
    if (after != null) Text(after, style = Type.footnote, color = palette.fgMuted)
    val needs = question.needs
    CardTitle(needs.text)
    if (!needs.example.isNullOrEmpty()) {
        Text(needs.example, Modifier.padding(top = Tokens.sp2), style = Type.subheadline, color = palette.fgMuted)
    }
}

@Composable
internal fun CardTitle(text: String, modifier: Modifier = Modifier) = Text(
    text,
    modifier.semantics { heading() },
    style = Type.headline.copy(fontWeight = FontWeight.SemiBold),
    color = palette.fgStrong
)

// Whole, however long it is.
@Composable
private fun Command(command: String?, edge: Dp) {
    if (command.isNullOrEmpty()) return
    Text(
        command,
        Modifier.padding(horizontal = edge).fillMaxWidth().clip(RoundedCornerShape(Tokens.radiusLg))
            .background(palette.groupCard).padding(horizontal = Tokens.sp6, vertical = Tokens.sp6),
        style = Mono,
        color = palette.fg
    )
}

// Rows to pick from, in one box.
@Composable
internal fun ChoiceBox(modifier: Modifier = Modifier, rows: @Composable ColumnScope.() -> Unit) = Column(
    modifier.fillMaxWidth().clip(RoundedCornerShape(Tokens.radiusLg)).background(palette.groupCard),
    content = rows
)

// A press on an answer gives it. What you typed is there again after an Undo.
@Composable
private fun Answers(
    question: Question,
    own: Boolean,
    enabled: Boolean,
    edge: Dp,
    onSend: (String) -> Unit
) {
    val side = Modifier.padding(horizontal = edge)
    val answers = question.needs.answers
    var typed by rememberSaveable { mutableStateOf("") }
    var writes by rememberSaveable { mutableStateOf(answers.isEmpty()) }
    if (answers.isNotEmpty()) {
        ChoiceBox(side) {
            answers.forEach { a -> PickLine(a.text, a.result, on = false, enabled) { onSend(a.text) } }
            if (own) PickLine("Something else", "", on = writes, enabled) { writes = !writes }
        }
    }
    if (own && writes) {
        Box(side) { WriteField(typed, { typed = it }, "Write your answer") }
        ButtonsAcross(side) {
            val ready = enabled && typed.isNotBlank()
            FootButton("Answer", { onSend(typed.trim()) }, filled = true, enabled = ready)
        }
    }
}

@Composable
internal fun PickLine(text: String, under: String, on: Boolean, enabled: Boolean = true, press: () -> Unit) = Row(
    Modifier.fillMaxWidth().heightIn(min = Tokens.touch).clickable(enabled, role = Role.Button, onClick = press)
        .padding(horizontal = Tokens.sp6, vertical = Tokens.sp5),
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp6),
    verticalAlignment = Alignment.CenterVertically
) {
    TileworkIcon(
        if (on) "mark-done" else "mark-empty",
        if (on) "Picked" else null,
        Tokens.icon,
        tint = if (on) palette.accent else palette.fgMuted
    )
    Column(Modifier.weight(1f)) {
        Text(text, style = Type.body.copy(fontWeight = FontWeight.Medium), color = palette.fg)
        if (under.isNotEmpty()) Text(under, style = Type.footnote, color = palette.fgMuted)
    }
}

// The box of a card to write in.
@Composable
internal fun WriteField(text: String, onText: (String) -> Unit, hint: String) {
    val shape = RoundedCornerShape(Tokens.radiusLg)
    Box(
        Modifier.fillMaxWidth().heightIn(min = Tokens.touch).clip(shape)
            .border(Tokens.hairline, palette.border, shape).padding(horizontal = Tokens.sp6, vertical = Tokens.sp4),
        contentAlignment = Alignment.CenterStart
    ) { InlineField(text, onText, hint, Modifier.fillMaxWidth(), placeholder = hint) }
}
