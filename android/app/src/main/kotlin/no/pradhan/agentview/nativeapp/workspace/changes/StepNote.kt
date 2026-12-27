package no.pradhan.agentview.nativeapp.workspace.changes

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import io.github.anshuman13.tilework.Mono
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import no.pradhan.agentview.nativeapp.app.hub.conflicts
import no.pradhan.agentview.nativeapp.app.hub.git
import no.pradhan.agentview.nativeapp.chat.buildpage.canWrite
import no.pradhan.agentview.nativeapp.chat.buildpage.said
import no.pradhan.agentview.nativeapp.chat.chats.line
import no.pradhan.agentview.nativeapp.codex.thread.STOP
import no.pradhan.agentview.nativeapp.ui.Big
import no.pradhan.agentview.nativeapp.ui.FootRow
import no.pradhan.agentview.nativeapp.ui.NamedPress
import no.pradhan.agentview.nativeapp.ui.NoteBox
import no.pradhan.agentview.nativeapp.workspace.ChangesPlace
import no.pradhan.agentview.nativeapp.workspace.CommitField
import no.pradhan.agentview.nativeapp.workspace.CommitStep
import no.pradhan.agentview.nativeapp.workspace.Committing
import no.pradhan.agentview.nativeapp.workspace.StepDoes
import no.pradhan.agentview.nativeapp.workspace.StepPress
import no.pradhan.agentview.nativeapp.workspace.StepShows
import no.pradhan.agentview.nativeapp.workspace.amendLabel
import no.pradhan.agentview.nativeapp.workspace.files
import no.pradhan.agentview.nativeapp.workspace.outsideText

// What comes next: where a push stands, what git stopped in, or what is not pushed. Its first button is at the foot.
@Composable
internal fun StepNote(s: CommitStep, c: Committing, onAct: (StepDoes) -> Unit) = Column {
    val (icon, tint) = signOf(s, c)
    val push = c.next.push
    val subject = c.next.commits.firstOrNull()?.subject.takeIf { s.shows == StepShows.COMMITS && c.next.unpushed == 1 }
    val more = when (s.shows) {
        StepShows.LINE -> push?.line
        StepShows.TORN -> outsideText(c.status.outside.conflicts)
        else -> null
    }
    NoteBox(
        icon,
        tint,
        s.title,
        text = listOfNotNull(more ?: s.under, s.under.takeIf { more != null }, subject).joinToString("\n"),
        buttons = notePresses(s, c).map { p -> NamedPress(p.label) { onAct(p.does) } },
        enabled = c.idle
    )
    if (s.shows == StepShows.TAIL) push?.tail?.let { LogText(it) }
}

@Composable
private fun signOf(s: CommitStep, c: Committing): Pair<String, Color> = when {
    s.shows == StepShows.LINE -> "mark-half" to palette.markGoing
    s.shows == StepShows.TORN || c.next.operation != null -> "mark-failed" to palette.err
    s.shows == StepShows.COMMITS || c.next.push == null -> "git-commit" to palette.fgMuted
    c.next.push.state == "done" -> "mark-complete" to palette.ok
    else -> "mark-failed" to palette.err
}

// What a check or git printed. It opens at the end, where they say why.
@Composable
private fun LogText(text: String) = Column(
    Modifier.padding(horizontal = Tokens.sp6).padding(bottom = Tokens.sp4).fillMaxWidth()
        .clip(RoundedCornerShape(Tokens.radiusLg)).background(palette.groupCard)
        .heightIn(max = Tokens.scrollShort).verticalScroll(rememberScrollState(Int.MAX_VALUE)).padding(Tokens.sp7)
) { Text(text.trimEnd(), style = Mono, color = palette.err) }

// The way out of what git stopped in is in the menu.
private fun ways(s: CommitStep) = listOfNotNull(s.main, s.second).filter { it.does != StepDoes.ABORT }

private val QUIET = setOf(StepDoes.STOP, StepDoes.CHAT)

// The foot has the commit while there is one to make, and what leads on from the step else.
internal fun footPresses(s: CommitStep, c: Committing) = if (c.field == CommitField.HIDDEN) {
    ways(s).filter { it.does !in QUIET }
} else {
    emptyList()
}

private fun notePresses(s: CommitStep, c: Committing) =
    if (c.places) listOf(StepPress("Solve in the session", StepDoes.SOLVE)) else ways(s) - footPresses(s, c).toSet()

// Whether the page has a next step of its own for the foot.
internal fun Committing.hasFoot() = !hub.readOnly && next.git &&
    (amends || field != CommitField.HIDDEN || places || step?.let { footPresses(it, this) }.orEmpty().isNotEmpty())

@Composable
internal fun ChangesFoot(c: Committing, place: ChangesPlace, onAct: (StepDoes) -> Unit) = FootRow {
    when {
        c.amends || c.field != CommitField.HIDDEN -> {
            val busy = c.draft.busy?.said?.trimEnd('\u2026')
            val label = if (c.amends) amendLabel(c.ticks, c.status.outside.staged.size) else "Commit ${files(c.count)}"
            Big(busy ?: label, { place.writing.value = true }, on = c.canWrite)
        }
        c.places -> Big("Solve it yourself", { place.solving.value = true }, on = c.idle)
        else -> {
            val presses = c.step?.let { footPresses(it, c) }.orEmpty()
            // The one that leads on stands at the end.
            presses.reversed().forEach { p ->
                Big(p.label, { onAct(p.does) }, main = p == presses.first(), on = c.idle)
            }
        }
    }
}
