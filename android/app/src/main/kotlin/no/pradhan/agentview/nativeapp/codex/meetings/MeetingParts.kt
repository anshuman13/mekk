package no.pradhan.agentview.nativeapp.codex.meetings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.InlineField
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreRow
import io.github.anshuman13.tilework.Panel
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.color
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.plural
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.coroutines.flow.update
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.notesTemplatePicks
import no.pradhan.agentview.nativeapp.app.hub.rememberNotesTemplate
import no.pradhan.agentview.nativeapp.codex.ChangedElsewhere
import no.pradhan.agentview.nativeapp.codex.HeldField
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.parseWhen
import no.pradhan.agentview.nativeapp.codex.rememberHeld
import no.pradhan.agentview.nativeapp.codex.shownTitle
import no.pradhan.agentview.nativeapp.codex.stripWhen
import androidx.compose.foundation.layout.Row as LRow

// Held by the page, so notes scrolled out of view are still saved.
@Composable
internal fun rememberNotes(hub: Hub, m: Row): HeldField {
    val notes = rememberHeld(hub, m, "notes")
    SaveSoon(notes)
    return notes
}

@Composable
internal fun SaveSoon(field: HeldField) = LaunchedEffect(field, field.typed) {
    delay(NOTES_SAVE_MS)
    field.save()
}

// Your notes, with headings to start from while they are empty.
@Composable
internal fun NotesField(hub: Hub, m: Row, notes: HeldField, focus: FocusRequester) {
    val pad = Modifier.fillMaxWidth().padding(horizontal = Tokens.headPad)
    if (hub.readOnly) {
        Text(notes.typed, pad, style = Type.body, color = palette.fg)
        return
    }
    InlineField(
        notes.typed,
        notes::type,
        "Notes",
        pad.padding(vertical = Tokens.sp4).focusRequester(focus),
        placeholder = "Write notes..."
    )
    ChangedElsewhere(notes, Modifier.padding(horizontal = Tokens.headPad, vertical = Tokens.sp4))
    if (notes.typed.isEmpty()) Headings(hub, m, notes)
}

@Composable
private fun Headings(hub: Hub, m: Row, notes: HeldField) =
    Box(Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp4)) {
        var open by remember { mutableStateOf(false) }
        Button(
            "Start from headings",
            { open = true },
            variant = ButtonVariant.Raised,
            size = ButtonSize.Sm,
            opens = true
        )
        Menu(open, { open = false }) {
            notesTemplateChips(m, hub.notesTemplatePicks()).forEach { t ->
                MenuItem(NOTES_TEMPLATES.getValue(t.key).label, "", {
                    open = false
                    notes.type(notesTemplateText(t.key))
                    hub.rememberNotesTemplate(m, t.key)
                }, checked = t.selected)
            }
        }
    }

// Asked while it runs: the answer tells the hub who the room's voice is.
@Composable
internal fun RoomQuestion(c: MeetingCtx) = Panel(Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp4)) {
    val answer = { me: Int -> c.actions.change(c.m, mapOf("room_me" to me), "Saved") }
    Text("Are you in the meeting room, on its microphone?", style = Type.body, color = palette.fg)
    LRow(horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
        Button("No", { answer(0) }, variant = ButtonVariant.Raised, size = ButtonSize.Sm)
        Button("Yes", { answer(1) }, variant = ButtonVariant.Raised, size = ButtonSize.Sm)
    }
}

@Composable
internal fun Pending(
    text: String
) = Text(
    text,
    Modifier.padding(horizontal = Tokens.sp8, vertical = Tokens.sp2),
    style = Type.body,
    color = palette.fgMuted
)

internal fun makeAction(c: MeetingCtx, text: String): Row? {
    val at = parseWhen(text, c.now)
    val title = stripWhen(text, at).ifEmpty { text }
    return c.hub.codex.capture(title, "open", c.m.profile, at?.at, mapOf("meeting_id" to c.m.id))
}

// The unticked lines of the notes that are no action yet.
@Composable
internal fun NoteActions(c: MeetingCtx, all: List<Row>) {
    val titles = all.filter { it.status == "open" || it.status == "done" }.map { shownTitle(it) }
    val lines = unmadeActions(c.m.str("notes") ?: "", titles) { t -> stripWhen(t, parseWhen(t, c.now)) }
    if (lines.isEmpty()) return
    MoreRow("Add ${plural(lines.size, "action")} from your notes", { addActions(c, lines) }, start = Tokens.listPad)
}

private fun addActions(c: MeetingCtx, lines: List<String>) {
    val made = lines.mapNotNull { makeAction(c, it) }
    if (made.isEmpty()) return
    c.actions.undoable("Added ${plural(made.size, "action")}") {
        made.forEach { c.hub.codex.update(it, mapOf("deleted" to true)) }
    }
}

private const val NOTES_SAVE_MS = 800L
