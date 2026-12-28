package no.pradhan.agentview.nativeapp.codex.meetings.after

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuEntries
import io.github.anshuman13.tilework.MenuEntry
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.color
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import no.pradhan.agentview.nativeapp.app.hub.pin
import no.pradhan.agentview.nativeapp.chat.buildpage.said
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingCtx
import no.pradhan.agentview.nativeapp.codex.meetings.taskWithUndo
import no.pradhan.agentview.nativeapp.codex.Row as TaskRow

// The summary of a meeting. A press on a sentence opens a small menu: pin it, make it a task, copy it.
@Composable
internal fun SummaryText(c: MeetingCtx, all: List<TaskRow>) {
    val summary = c.m.str("summary").orEmpty()
    val blocks = remember(summary) { summaryBlocks(summary) }
    var open by rememberSaveable(c.m.key) { mutableStateOf(false) }
    val fold = foldAt(blocks).takeUnless { open }
    Column(
        Modifier.padding(horizontal = Tokens.headPad, vertical = Tokens.sp2),
        verticalArrangement = Arrangement.spacedBy(Tokens.sp4)
    ) {
        blocks.take(fold ?: blocks.size).forEach { b ->
            if (b.kind == BlockKind.Bullet) {
                Row(horizontalArrangement = Arrangement.spacedBy(Tokens.sp6)) {
                    Text("\u2022", style = Type.body, color = palette.fgMuted)
                    Said(c, all, b)
                }
            } else {
                Said(c, all, b)
            }
        }
        if (fold != null) MoreRow("Show all", { open = true }, start = 0.dp, wide = false)
    }
}

// One block of the summary. The sentence whose menu is open has a ground.
@Composable
private fun Said(c: MeetingCtx, all: List<TaskRow>, b: SummaryBlock) {
    var pressed by remember(b.text) { mutableStateOf<IntRange?>(null) }
    val ground = palette.accentSoft
    val words = buildAnnotatedString {
        append(b.text)
        b.bold.forEach { addStyle(SpanStyle(fontWeight = FontWeight.SemiBold), it.first, it.last + 1) }
        pressed?.let { addStyle(SpanStyle(background = ground), it.first, it.last + 1) }
        b.sentences.forEachIndexed { i, at -> addPress("sentence-$i", at) { pressed = at } }
    }
    val style = if (b.kind == BlockKind.Heading) Type.headline else Type.body
    Box {
        Text(words, style = style, color = palette.fg)
        val said = pressed?.let { b.text.substring(it) }.orEmpty()
        Menu(pressed != null, { pressed = null }) { MenuEntries(sentenceEntries(c, all, said), { pressed = null }) }
    }
}

// Words to press that look like the text around them.
internal fun AnnotatedString.Builder.addPress(tag: String, at: IntRange, onPress: () -> Unit) =
    addLink(LinkAnnotation.Clickable(tag, TextLinkStyles(SpanStyle())) { onPress() }, at.first, at.last + 1)

@Composable
private fun sentenceEntries(c: MeetingCtx, all: List<TaskRow>, said: String): List<MenuEntry> {
    val copyText = rememberCopyText()
    val copy = MenuEntry("Copy", "copy") { copyText(said, "Sentence") }
    if (c.hub.readOnly) return listOf(copy)
    val pinned = pinOf(all, said)
    val pin = if (pinned == null) {
        MenuEntry("Keep it at the top", "pin") { c.ops.pins.pin(said, c.m) }
    } else {
        MenuEntry("Unpin", "pin") { c.ops.pins.unpin(pinned) }
    }
    val task = MenuEntry("Make a task", "add") {
        taskWithUndo(c, said)
    }
    return listOf(pin, task, copy)
}
