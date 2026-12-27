package no.pradhan.agentview.nativeapp.finance.personal

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.FieldLabel
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreButton
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonObject
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.lookAgain
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.finance.finance
import no.pradhan.agentview.nativeapp.net.READ_ONLY_SENT
import no.pradhan.agentview.nativeapp.ops.dayWord
import no.pradhan.agentview.nativeapp.ui.LocalAway
import java.time.LocalDate

private const val NAME_WEIGHT = 1.4f

// An open form: what it says, and what is typed in it, which stays in memory until Save or Cancel.
@Stable
private class OpenForm(private val drafts: MoneyDrafts, val edit: PersonalEdit, data: PersonalData) {
    private val draft = drafts.of(edit)
    val first = initialForm(edit, data)
    var typedAt by mutableStateOf(draft?.at)
        private set
    var form by mutableStateOf(draft?.let { resumed(it, first) } ?: first)
        private set
    var busy by mutableStateOf(false)
    var error by mutableStateOf<String?>(null)

    fun type(next: PersonalForm) {
        form = next
        drafts.keep(edit, first, next, System.currentTimeMillis())
    }

    fun clear() {
        form = first
        typedAt = null
        drafts.forget(edit)
    }

    fun type(f: FormField, text: String) = type(typedIn(form, first, f, text, LocalDate.now().toString()))
    fun line(i: Int, line: FormLine) = type(
        form.copy(lines = form.lines.mapIndexed { j, x -> if (j == i) line else x })
    )
    fun addLine() = type(form.copy(lines = form.lines + FormLine()))
    fun removeLine(i: Int) = type(form.copy(lines = form.lines.filterIndexed { j, _ -> j != i }))
}

// My finances edit sheet (web PersonalSheet): posts one change to the mini, then reloads the view. Refusals show
// inline.
@Composable
fun PersonalSheet(hub: Hub, edit: PersonalEdit, data: PersonalData, onClose: () -> Unit, onSaved: () -> Unit) {
    val scope = rememberCoroutineScope()
    val open = remember(edit) { OpenForm(hub.moneyDrafts, edit, data) }
    val post: (JsonObject) -> Unit = { change ->
        if (hub.readOnly) {
            hub.notify(READ_ONLY_SENT)
            onClose()
        } else {
            open.busy = true
            open.error = null
            scope.launch {
                hub.finance.savePersonal(change)
                    .onSuccess {
                        open.clear()
                        onSaved()
                        onClose()
                    }
                    .onFailure { open.error = it.message ?: "Could not save" }
                open.busy = false
            }
        }
    }
    val save: () -> Unit = {
        formChange(edit, open.form).let { r -> if (r.change != null) post(r.change) else open.error = r.error }
    }
    Sheet(onClose, editTitle(edit), action = removeMenu(edit, open.busy, post)) {
        Column(
            Modifier.imePadding().padding(vertical = Tokens.sp4),
            verticalArrangement = Arrangement.spacedBy(Tokens.sp4)
        ) {
            open.typedAt?.let { TypedBefore(it, open::clear) }
            FormFields(open)
            linesLabel(edit)?.let { FormLines(it, open) }
            open.error?.let { Text(it, style = Type.footnote, color = palette.loss) }
            FormFoot(hub, open.busy, save) {
                open.clear()
                onClose()
            }
        }
    }
}

// What stands in the form is from before.
@Composable
private fun TypedBefore(at: Long, onClear: () -> Unit) = Row(
    Modifier.fillMaxWidth(),
    horizontalArrangement = Arrangement.SpaceBetween,
    verticalAlignment = Alignment.CenterVertically
) {
    val now = System.currentTimeMillis()
    val day = dayWord(at, now).takeIf { it != "today" }?.let { "$it " }.orEmpty()
    Text("You typed this ${day}at ${clock(at)}", style = Type.footnote, color = palette.fgMuted)
    Button("Clear", onClear, size = ButtonSize.Sm)
}

// Without the Mac nothing can be saved, and what is typed stays.
@Composable
private fun FormFoot(hub: Hub, busy: Boolean, onSave: () -> Unit, onCancel: () -> Unit) = Column {
    val away = LocalAway.current
    if (away) {
        Text("The Mac does not answer. What you typed stays here.", style = Type.footnote, color = palette.fgMuted)
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Tokens.sp4, Alignment.End)) {
        Button("Cancel", onCancel)
        if (away) Button("Retry", { hub.lookAgain() })
        Button(if (busy) "Saving…" else "Save", onSave, variant = ButtonVariant.Filled, enabled = !busy && !away)
    }
}

private val DECIMAL = KeyboardOptions(keyboardType = KeyboardType.Decimal)

@Composable
private fun FormFields(open: OpenForm) = editFields(open.edit).forEach { f ->
    FieldLabel(f.label)
    TextField(
        open.form.values[f.key] ?: "",
        { open.type(f, it) },
        placeholder = when (f.kind) {
            FieldKind.Day -> "YYYY-MM-DD"
            FieldKind.Month -> "YYYY-MM"
            else -> ""
        },
        singleLine = true,
        keyboardOptions = when (f.kind) {
            FieldKind.Kroner, FieldKind.Number -> DECIMAL
            else -> KeyboardOptions.Default
        }
    )
    dayNote(open.form, open.first, f)?.let { Text(it, style = Type.footnote, color = palette.fgMuted) }
}

@Composable
private fun FormLines(label: String, open: OpenForm) {
    FieldLabel(label)
    open.form.lines.forEachIndexed { i, l ->
        Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(Tokens.sp4),
            verticalAlignment = Alignment.CenterVertically
        ) {
            TextField(
                l.name,
                { open.line(i, l.copy(name = it)) },
                Modifier.weight(NAME_WEIGHT),
                placeholder = "Name",
                singleLine = true
            )
            TextField(
                l.amount,
                { open.line(i, l.copy(amount = it)) },
                Modifier.weight(1f),
                placeholder = "NOK",
                singleLine = true,
                keyboardOptions = DECIMAL
            )
            IconBtn("trash", "Remove ${l.name.ifEmpty { "line ${i + 1}" }}", { open.removeLine(i) })
        }
    }
    Row { Button("Add line", open::addLine, size = ButtonSize.Sm, icon = "add") }
}

// The form's menu with Remove, which asks first. Null when there is nothing to remove.
private fun removeMenu(edit: PersonalEdit, busy: Boolean, post: (JsonObject) -> Unit): (@Composable () -> Unit)? {
    val change = removeChange(edit)
    val ask = removeAsk(edit)
    if (change == null || ask == null) return null
    return {
        var asking by remember(edit) { mutableStateOf(false) }
        MoreButton { close ->
            MenuItem("Remove", "trash", {
                close()
                asking = true
            }, danger = true, enabled = !busy)
        }
        if (asking) {
            ConfirmDialog(ask.title, ask.detail, "Remove", { post(change) }, forGood = true) { asking = false }
        }
    }
}
