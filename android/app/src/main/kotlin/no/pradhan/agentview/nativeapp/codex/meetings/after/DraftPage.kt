package no.pradhan.agentview.nativeapp.codex.meetings.after

import android.content.Context
import android.content.Intent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreButton
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.color
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import no.pradhan.agentview.nativeapp.app.hub.send
import no.pradhan.agentview.nativeapp.app.text
import no.pradhan.agentview.nativeapp.codex.ChangedElsewhere
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingCtx
import no.pradhan.agentview.nativeapp.codex.meetings.SaveSoon
import no.pradhan.agentview.nativeapp.codex.meetings.followUpText
import no.pradhan.agentview.nativeapp.codex.meetings.namesLine
import no.pradhan.agentview.nativeapp.codex.meetings.peopleOf
import no.pradhan.agentview.nativeapp.codex.rememberHeld

// The text to everybody after a meeting: you change it, then copy or share it, and nothing is sent by itself. While you
// did not touch it, it follows the tasks and is not saved.

private const val LINES = 8

@Composable
internal fun FollowUpPart(c: MeetingCtx, all: List<Row>) {
    val people = namesLine(peopleOf(c.m))
    DraftPart(
        c,
        AfterPart.FollowUp,
        "follow_up",
        remember(c.m, all) { followUpText(c.m, all) },
        if (people.isEmpty()) null else "To $people",
        meetingTitle(c.m)
    )
}

// text is what the column stands for while it is empty.
@Composable
private fun DraftPart(
    c: MeetingCtx,
    part: AfterPart,
    column: String,
    text: String,
    line: String?,
    subject: String
) {
    val field = rememberHeld(c.hub, c.m, column, text)
    SaveSoon(field)
    val copyText = rememberCopyText()
    val context = LocalContext.current
    val changed = !c.m.str(column).isNullOrBlank() && !c.hub.readOnly
    val startOver = {
        field.save()
        c.actions.change(c.hub.codex.current(c.m), mapOf(column to null), "Written again")
    }
    PartPage(c, part, line, {
        if (changed) {
            MoreButton { close ->
                MenuItem("Start over", "history", {
                    close()
                    startOver()
                })
            }
        }
    }) {
        Column(
            Modifier.weight(1f).imePadding().verticalScroll(rememberScrollState())
                .padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
            Arrangement.spacedBy(Tokens.sp4)
        ) {
            if (c.hub.readOnly) {
                SelectionContainer { Text(field.typed, style = Type.body, color = palette.fg) }
            } else {
                TextField(field.typed, field::type, Modifier.fillMaxWidth(), minLines = LINES)
                ChangedElsewhere(field)
            }
        }
        ButtonRow(Modifier.padding(vertical = Tokens.sp6)) {
            Button("Copy", { copyText(field.typed, part.label) })
            Button("Share", { share(context, subject, field.typed) }, variant = ButtonVariant.Filled)
        }
    }
}

private fun share(context: Context, subject: String, text: String) {
    val send = Intent(Intent.ACTION_SEND).setType("text/plain")
        .putExtra(Intent.EXTRA_SUBJECT, subject)
        .putExtra(Intent.EXTRA_TEXT, text)
    context.startActivity(Intent.createChooser(send, null))
}
