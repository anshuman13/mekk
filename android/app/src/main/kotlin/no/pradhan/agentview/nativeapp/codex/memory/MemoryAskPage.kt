package no.pradhan.agentview.nativeapp.codex.memory

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.Loading
import io.github.anshuman13.tilework.Rest
import io.github.anshuman13.tilework.RoundAction
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.aboveSnacks
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.lookAgain
import no.pradhan.agentview.nativeapp.codex.RefusedLine
import no.pradhan.agentview.nativeapp.codex.wiki.Change
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.PageLine
import no.pradhan.agentview.nativeapp.ui.SaidText
import no.pradhan.agentview.nativeapp.ui.SaysLine
import no.pradhan.agentview.nativeapp.ui.WhereHeader
import no.pradhan.agentview.nativeapp.ui.WordsBox
import no.pradhan.agentview.nativeapp.codex.Row as Fact

private const val TITLE_LINES = 12
private const val SETTLED = "Settled, it is not asked again"
private const val TWO = "These two say different things"

// One that waits for an answer, with the answers at the foot. What was answered stands there with Undo and Next.
@Composable
internal fun ColumnScope.AskPage(v: MemoryView, onBack: () -> Unit) {
    val ask = v.ask
    val said = v.page.said
    WhereHeader("lightbulb", "Memory", onBack) {
        val fact = (ask as? MemoryAsk.Suggested)?.fact ?: (ask as? MemoryAsk.Old)?.fact
        if (fact != null && said == null && v.answers) {
            RoundAction("edit", "Edit", { v.page.open(MemoryPlace.Words, listOf(fact.key)) })
        }
    }
    if (!v.st.loaded) return Loading("Loading memories…")
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        NotSynced(v, Modifier.padding(horizontal = Tokens.headPad))
        when {
            said != null -> {
                LargeTitle(said.title, lines = TITLE_LINES)
                SaysLine(said.text)
            }
            ask != null -> Question(v, ask)
            else -> PageLine("This is answered.")
        }
    }
    Rest(ask?.id) {
        if (said != null) SaidButtons(v, said) else if (ask != null && v.answers) Answers(v, ask)
    }
}

@Composable
private fun SaidButtons(v: MemoryView, said: MemorySaid) = FootButtons(v.hub.shell.snackFloor) {
    val page = v.page
    val at = page.about.firstOrNull().orEmpty()
    FootButton("Undo", {
        said.undo()
        page.open(MemoryPlace.Ask, listOf(at))
    })
    val next = v.asks.firstOrNull { it.id != at }
    if (next == null) {
        FootButton("Done", page::list, filled = true)
    } else {
        FootButton("Next", { page.open(MemoryPlace.Ask, listOf(next.id)) }, filled = true)
    }
}

@Composable
private fun Question(v: MemoryView, ask: MemoryAsk) = when (ask) {
    is MemoryAsk.Suggested -> {
        MemoryText(v, ask.fact)
        ask.old?.let {
            GroupName("In place of", first = true)
            PageLine(it.str("text").orEmpty())
        }
        SaidText("May every new session remember this?")
    }

    is MemoryAsk.Disagree -> {
        LargeTitle(TWO)
        PageLine("Both are told to every session now")
        OneOfTwo(v, ask, ask.old, ask.new)
        OneOfTwo(v, ask, ask.new, ask.old)
    }

    is MemoryAsk.Old -> {
        MemoryText(v, ask.fact)
        SaidText("${ask.why} Is this still true?")
    }
}

// Writes the answer, and says it in the place of the question.
private fun MemoryView.settle(ask: MemoryAsk, changes: List<Change>, text: String) {
    val title = if (ask is MemoryAsk.Disagree) TWO else askTitle(ask)
    ops.answer(changes)?.let { page.said = MemorySaid(title, text, it) }
}

@Composable
private fun Answers(v: MemoryView, ask: MemoryAsk) = FootButtons(v.hub.shell.snackFloor) {
    when (ask) {
        is MemoryAsk.Suggested -> {
            FootButton("No", { v.settle(ask, v.ops.no(ask.fact), "Not remembered") })
            FootButton("Yes", { v.settle(ask, v.ops.yes(ask.fact), TOLD_ALL) }, filled = true)
        }

        is MemoryAsk.Disagree -> {
            FootButton("Keep both", { v.settle(ask, listOf(keepBoth(ask.new, ask.old)), SETTLED) })
            FootButton("Write it again", {
                v.page.open(MemoryPlace.Again, listOf(ask.new.key, ask.old.key))
            })
        }

        is MemoryAsk.Old -> {
            val now = System.currentTimeMillis()
            FootButton("Forget", { v.settle(ask, listOf(retiredNow(ask.fact, now)), "Forgotten") })
            FootButton("Still true", { v.settle(ask, listOf(stillTrue(ask.fact, now)), TOLD_ALL) }, filled = true)
        }
    }
}

// The answers under the page, each as wide as it.
@Composable
internal fun BottomButtons(hub: Hub, buttons: @Composable ColumnScope.() -> Unit) = Column(
    Modifier.aboveSnacks(hub.shell.snackFloor).padding(horizontal = Tokens.listPad, vertical = Tokens.sp6),
    Arrangement.spacedBy(Tokens.sp4),
    content = buttons
)

@Composable
private fun OneOfTwo(v: MemoryView, ask: MemoryAsk, kept: Fact, other: Fact) = WordsBox(
    memoryFrom(kept, v.now).head,
    ""
) {
    Text(kept.str("text").orEmpty(), style = Type.body, color = palette.fgStrong)
    if (v.answers) {
        Button(
            "Keep this one",
            { v.settle(ask, keepOne(kept, other, System.currentTimeMillis()), SETTLED) },
            variant = ButtonVariant.Raised
        )
    }
}

// A memory in large words, with where it came from. A press on that opens its chat.
@Composable
internal fun MemoryText(v: MemoryView, f: Fact) {
    val from = memoryFrom(f, v.now)
    val open = rememberOpenChat(v.hub)
    LargeTitle(f.str("text").orEmpty(), lines = TITLE_LINES)
    val chat = from.chat
    PageLine(from.head, if (chat == null) Modifier else Modifier.clickable { open(chat) })
    from.words?.let { SaidText(if (it.startsWith("Before: ") || it == "Written by you") it else "> $it") }
}

@Composable
internal fun NotSynced(v: MemoryView, modifier: Modifier = Modifier) =
    RefusedLine(v.st, v.now, v.hub::lookAgain, modifier.padding(bottom = Tokens.sp6))

@Composable
internal fun Muted(text: String) =
    Text(text, Modifier.padding(bottom = Tokens.sp6), style = Type.body, color = palette.fgMuted)

// A muted line over the words it is about.
@Composable
internal fun About(
    head: String,
    text: String?,
    modifier: Modifier = Modifier.padding(bottom = Tokens.sp10)
) = Column(modifier) {
    Text(head, Modifier.padding(bottom = Tokens.sp2), style = Type.body, color = palette.fgMuted)
    if (!text.isNullOrEmpty()) Text(text, style = Type.body, color = palette.fg)
}
