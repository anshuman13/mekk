package no.pradhan.agentview.nativeapp.workspace.changes

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.InlineField
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.changes
import no.pradhan.agentview.nativeapp.app.hub.write
import no.pradhan.agentview.nativeapp.app.text
import no.pradhan.agentview.nativeapp.chat.buildpage.canWrite
import no.pradhan.agentview.nativeapp.chat.buildpage.said
import no.pradhan.agentview.nativeapp.chat.composer.BoxFrame
import no.pradhan.agentview.nativeapp.chat.composer.ClosesOnBack
import no.pradhan.agentview.nativeapp.chat.composer.SendArrow
import no.pradhan.agentview.nativeapp.workspace.CommitField
import no.pradhan.agentview.nativeapp.workspace.Committing
import no.pradhan.agentview.nativeapp.workspace.alsoCommits
import no.pradhan.agentview.nativeapp.workspace.amendLabel
import no.pradhan.agentview.nativeapp.workspace.files

// The message of the commit over the keyboard, with what the arrow does. An empty field is filled from the changes.
@Composable
internal fun MessageBox(c: Committing, onDismiss: () -> Unit) {
    val draft = c.draft
    var only by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(Unit) { if (draft.text.isBlank()) c.write() }
    val pushes = c.next.remote && !c.amends && c.field == CommitField.MAIN
    Sheet(onDismiss, null, padded = false, full = false) {
        Column(
            Modifier.imePadding().padding(horizontal = Tokens.listPad).padding(bottom = Tokens.sp4),
            verticalArrangement = Arrangement.spacedBy(Tokens.sp4)
        ) {
            BoxTop(c, only.takeIf { pushes }, { only = it }, onDismiss)
            val push = pushes && !only
            WordsBox(c, if (push) "Commit and push" else "Commit") {
                c.commit(push)
                onDismiss()
            }
            if (draft.unwritten) {
                Text(UNWRITTEN, style = Type.footnote, color = palette.err)
            } else {
                alsoCommits(c.status.outside.staged, c.next.operation != null)?.let {
                    Text(it, style = Type.footnote, color = palette.fgMuted)
                }
            }
        }
    }
}

// What goes in, and whether it is pushed too, where it can be.
@Composable
private fun BoxTop(c: Committing, only: Boolean?, onPick: (Boolean) -> Unit, onDismiss: () -> Unit) = Row(
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)
) {
    Text(boxTitle(c), style = Type.headline, color = palette.fgStrong)
    if (only != null) WayChip(only, onPick)
    if (c.amends) {
        Button("Cancel", {
            c.draft.endAmend()
            onDismiss()
        }, size = ButtonSize.Sm)
    }
}

@Composable
private fun WordsBox(c: Committing, action: String, onSend: () -> Unit) = BoxFrame(open = true) {
    val draft = c.draft
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    InlineField(
        draft.text,
        { draft.text = it },
        "What you changed",
        Modifier.fillMaxWidth().padding(horizontal = Tokens.sp7).focusRequester(focus),
        placeholder = draft.busy?.said ?: "What you changed",
        maxLines = FIELD_LINES
    )
    Row(verticalAlignment = Alignment.CenterVertically) {
        IconBtn("sparkle", "Write the message", c::write, enabled = c.canWrite)
        Spacer(Modifier.weight(1f))
        SendArrow(action, c.canWrite && draft.text.isNotBlank(), onSend)
    }
}

private fun boxTitle(c: Committing) =
    if (c.amends) amendLabel(c.ticks, c.status.outside.staged.size) else files(c.count)

@Composable
private fun WayChip(only: Boolean, onPick: (Boolean) -> Unit) = Box {
    var open by remember { mutableStateOf(false) }
    ClosesOnBack(open) { open = false }
    Button(
        if (only) "Commit only" else "Commit and push",
        { open = true },
        variant = ButtonVariant.Outlined,
        size = ButtonSize.Sm,
        opens = true
    )
    Menu(open, { open = false }, keepKeyboard = true, round = true) {
        listOf(false to "Commit and push", true to "Commit only").forEach { (way, label) ->
            MenuItem(label, "", {
                open = false
                onPick(way)
            }, checked = only == way)
        }
    }
}

private const val UNWRITTEN = "The message could not be written. Write it yourself, or try again."
private const val FIELD_LINES = 6
