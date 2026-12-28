package no.pradhan.agentview.nativeapp.chat.buildpage

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.ui.GroupName

// A row of a build: a feature, a task or a screen, with its mark, what it is about and a word where it needs one.
@Composable
internal fun WorkLine(name: String, word: String?, onOpen: (() -> Unit)?, mark: Mark, under: String = "") = Row(
    Modifier.fillMaxWidth().heightIn(min = Tokens.touch)
        .then(if (onOpen == null) Modifier else Modifier.clickable(onClick = onOpen))
        .padding(horizontal = Tokens.headPad, vertical = Tokens.sp5),
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp6),
    verticalAlignment = Alignment.CenterVertically
) {
    // The word beside it says the same.
    WorkMark(mark, if (word == null) Modifier else Modifier.clearAndSetSemantics {}, word)
    Column(Modifier.weight(1f)) {
        Text(name, style = Type.body.copy(fontWeight = FontWeight.Medium), color = palette.fgStrong)
        if (under.isNotEmpty()) Text(under, style = Type.footnote, color = palette.fgMuted)
    }
    if (word != null) Text(word, style = Type.footnote, color = palette.fgMuted)
}

@Composable
internal fun TaskLine(page: BuildPage, row: WorkRow) =
    WorkLine(row.name, row.word, { page.open(Body.Task, "${row.n}") }, row.mark)

// What you left out is no failure.
private val OUT = setOf("Left out", "Removed", "Not run")

@Composable
internal fun WorkMark(mark: Mark, modifier: Modifier = Modifier, word: String? = null) {
    val (icon, tint, said) = when (mark) {
        Mark.Waiting -> Triple("mark-empty", palette.fgMuted, "Not started")
        Mark.Working, Mark.Planning -> Triple("mark-half", palette.warn, "Working")
        Mark.NeedsYou -> Triple("mark-question", palette.fgStrong, "Needs you")
        Mark.NotBuilt -> if (word in OUT) {
            Triple("mark-minus", palette.fgMuted, "Left out")
        } else {
            Triple("mark-failed", palette.err, "Not built")
        }
        Mark.Done -> Triple("mark-done", palette.accent, "Done")
    }
    TileworkIcon(icon, said, Tokens.icon, modifier, tint = tint)
}

// The name of a part of the page, with what stands at its end.
@Composable
internal fun PartName(label: String, action: (@Composable () -> Unit)? = null) =
    Row(verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f)) { GroupName(label, first = true) }
        if (action != null) Box(Modifier.padding(end = Tokens.headPad)) { action() }
    }

// The way to the session of an agent. mark: how its work stands.
@Composable
internal fun AgentLine(text: String, under: String, mark: Mark?, onOpen: (() -> Unit)?) = Row(
    Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4).fillMaxWidth()
        .clip(RoundedCornerShape(Tokens.radiusLg)).background(palette.groupCard)
        .then(if (onOpen == null) Modifier else Modifier.clickable(onClickLabel = "Open its session", onClick = onOpen))
        .heightIn(min = Tokens.touch).padding(horizontal = Tokens.sp6, vertical = Tokens.sp5),
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp6),
    verticalAlignment = Alignment.CenterVertically
) {
    if (mark != null) WorkMark(mark, Modifier.clearAndSetSemantics {})
    Column(Modifier.weight(1f)) {
        Text(text, style = Type.body.copy(fontWeight = FontWeight.Medium), color = palette.fgStrong)
        if (under.isNotEmpty()) Text(under, style = Type.footnote, color = palette.fgMuted)
    }
    if (onOpen != null) TileworkIcon("chevron-right", null, Tokens.icon, tint = palette.fgMuted)
}
