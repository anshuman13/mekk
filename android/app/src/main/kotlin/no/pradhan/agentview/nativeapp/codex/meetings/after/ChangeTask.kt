package no.pradhan.agentview.nativeapp.codex.meetings.after

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.FormSheet
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.SearchField
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.chat.transcript.s
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.board.tint
import no.pradhan.agentview.nativeapp.codex.firstName
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingCtx
import no.pradhan.agentview.nativeapp.codex.sheets.MoveSheet
import no.pradhan.agentview.nativeapp.codex.tasks.dayTimeWords
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle

// The two sheets of a task that waits for a yes: Change the task, with its words, its day and who does it, and Who does
// this?, which gives it to somebody at once.

// It closes when another device handled the task meanwhile.
@Composable
internal fun ChangeOf(c: MeetingCtx, ticks: Ticks, key: String?, onDismiss: () -> Unit) {
    if (key == null) return
    val row = ticks.tasks.firstOrNull { it.key == key }
    val gone by rememberUpdatedState(onDismiss)
    if (row != null) ChangeTask(c, row, onDismiss) else LaunchedEffect(key) { gone() }
}

private enum class Asks { Due, Who }

@Composable
private fun ChangeTask(c: MeetingCtx, r: Row, onDismiss: () -> Unit) {
    var title by rememberSaveable(r.key) { mutableStateOf(taskTitle(r)) }
    var at by rememberSaveable(r.key) { mutableStateOf(r.at) }
    var asks by rememberSaveable(r.key) { mutableStateOf<Asks?>(null) }
    val patch = changePatch(r, title, at)
    val save = { more: Map<String, Any?>, said: String ->
        onDismiss()
        if (patch.isNotEmpty() || more.isNotEmpty()) c.actions.several(listOf(r to patch + more)) { said }
    }
    FormSheet("Change the task", "Save", title.isNotBlank(), patch.isNotEmpty(), {
        save(emptyMap(), "Task changed")
    }, onDismiss) {
        TextField(title, { title = it }, Modifier.padding(horizontal = Tokens.listPad), label = "Task")
        SettingsRow(
            "Due",
            value = at?.let { t -> dayTimeWords(t, c.now).replaceFirstChar { it.uppercase() } } ?: "No date",
            onClick = { asks = Asks.Due }
        )
        SettingsRow("Who does it", value = "You", onClick = { asks = Asks.Who })
    }
    when (asks) {
        null -> Unit
        Asks.Due -> MoveSheet(c.now, { to, _ -> at = to }, due = true) { asks = null }
        // With what was changed before.
        Asks.Who -> WhoSheet(c, { asks = null }) { who -> save(givePatch(r, who), "Given to ${firstName(who)}") }
    }
}

@Composable
private fun WhoSheet(c: MeetingCtx, onDismiss: () -> Unit, onGive: (String) -> Unit) {
    var find by rememberSaveable { mutableStateOf("") }
    val typed = find.trim()
    val people = remember(c.st.meetings, c.st.items, c.m.key, typed) {
        if (typed.isEmpty()) {
            whoFirst(c.m, c.st.meetings, c.now)
        } else {
            whoNamed(typed, c.m, c.st.meetings, c.st.items)
        }
    }
    Sheet(onDismiss, "Who does this?", padded = false) {
        SearchField(find, { find = it }, "Find or add a person")
        if (typed.isEmpty()) ListRow("You", onClick = onDismiss)
        people.forEach { s ->
            ListRow(s.name, "Was there".takeIf { s.there }, onClick = { onGive(s.name) })
        }
        if (typed.isNotEmpty() && people.isEmpty()) {
            ListRow(
                "Add $typed",
                leading = { TileworkIcon("add", null, Tokens.icon, tint = palette.fgMuted) },
                onClick = { onGive(typed) }
            )
        }
    }
}
