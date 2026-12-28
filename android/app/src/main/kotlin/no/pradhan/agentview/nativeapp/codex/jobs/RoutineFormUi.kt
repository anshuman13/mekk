package no.pradhan.agentview.nativeapp.codex.jobs

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.ChoiceRow
import io.github.anshuman13.tilework.FormSheet
import io.github.anshuman13.tilework.Group
import io.github.anshuman13.tilework.Hairline
import io.github.anshuman13.tilework.SettingsRow
import io.github.anshuman13.tilework.Sheet
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.TimeDialog
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.DAYS_PER_WEEK
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.settings.ChoiceSetting
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.WhereHeader

private val TELLS = listOf("1" to "When it found something", "0" to "Every time")
private const val PROMPT_LINES = 4
internal const val BROWSER_WARNS = "It uses the browser with your pages signed in, and nobody watches."

private enum class FormPicker { Account, Tools, Day, Time }

// The words and rows that differ between a new routine and a saved one.
private class FormLook(
    val title: String,
    val action: String,
    val profile: String,
    val rows: JobFields,
    val new: Boolean = false
)

@Composable
internal fun NewRoutineSheet(
    hub: Hub,
    profile: String,
    start: RoutineForm,
    onCreate: (Row) -> Unit,
    onDismiss: () -> Unit
) {
    RoutineSheet(hub, FormLook("New routine", "Create", profile, NEW_ROWS, new = true), start, { _, form ->
        onCreate(newRoutine(profile, form, System.currentTimeMillis()))
    }, onDismiss)
}

@Composable
internal fun EditRoutineSheet(hub: Hub, actions: TaskActions, job: Row, onDismiss: () -> Unit) {
    val look = FormLook("Edit routine", "Save", job.profile, jobFields(job))
    RoutineSheet(hub, look, routineForm(job), { from, to ->
        val patch = formEdits(from, to)
        if (patch.isNotEmpty()) actions.change(job, patch, "Routine saved")
    }, onDismiss)
}

// A new routine as a page. Nothing is saved before Make routine.
@Composable
internal fun NewRoutinePage(
    hub: Hub,
    profile: String,
    start: RoutineForm,
    onCreate: (Row) -> Unit,
    onDone: () -> Unit
) = Column(Modifier.fillMaxSize()) {
    var form by rememberSaveable { mutableStateOf(start) }
    BackHandler(onBack = onDone)
    WhereHeader("sync", "Routines", onDone)
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        LargeTitle(form.name.ifBlank { "New routine" })
        RoutineFields(hub, FormLook("", "", profile, NEW_ROWS, new = true), form) { form = it }
    }
    FootButtons(hub.shell.snackFloor) {
        FootButton("Make routine", {
            onCreate(newRoutine(profile, form, System.currentTimeMillis()))
            onDone()
        }, filled = true, enabled = form.ready)
    }
}

private val NEW_ROWS = JobFields(provider = false, account = true, quiet = true, tools = true)

@Composable
private fun RoutineSheet(
    hub: Hub,
    look: FormLook,
    start: RoutineForm,
    onSave: (from: RoutineForm, to: RoutineForm) -> Unit,
    onDismiss: () -> Unit
) {
    val from = rememberSaveable { start }
    var form by rememberSaveable { mutableStateOf(from) }
    FormSheet(look.title, look.action, form.ready, formEdits(from, form).isNotEmpty(), {
        onSave(from, form)
        onDismiss()
    }, onDismiss) { RoutineFields(hub, look, form) { form = it } }
}

// What it does, when it runs, when it tells you, what it may use and its account.
@Composable
private fun RoutineFields(hub: Hub, look: FormLook, form: RoutineForm, change: (RoutineForm) -> Unit) {
    var picker by remember { mutableStateOf<FormPicker?>(null) }
    val probe = rememberMcpProbe(hub)
    val pick = { to: FormPicker -> picker = to }
    FormText(form, look.new, change)
    ScheduleGroup(form, change, pick)
    if (look.rows.quiet) {
        Group {
            ChoiceSetting("Tells me", TELLS, if (form.quiet) "1" else "0") { change(form.copy(quiet = it == "1")) }
        }
    }
    AccessGroup(form, look, probe, pick)
    if (look.rows.tools && usesBrowser(form.tools)) Footnote(BROWSER_WARNS)
    picker?.let { FormPickerSheet(hub, it, form, look.profile, probe, change) { picker = null } }
}

@Composable
private fun FormPickerSheet(
    hub: Hub,
    picker: FormPicker,
    form: RoutineForm,
    profile: String,
    probe: McpProbe,
    onChange: (RoutineForm) -> Unit,
    onDismiss: () -> Unit
) = when (picker) {
    FormPicker.Account -> JobAccountSheet(profile, form.account, { onChange(form.copy(account = it)) }, onDismiss)
    FormPicker.Tools ->
        JobToolsSheet(hub, form.tools.orEmpty(), probe, { onChange(form.copy(tools = it)) }, onDismiss)
    FormPicker.Day -> DaySheet(form.day, { onChange(form.copy(day = it)) }, onDismiss)
    FormPicker.Time -> RoutineTime(form.time, { onChange(form.copy(time = it)) }, onDismiss)
}

@Composable
private fun AccessGroup(form: RoutineForm, look: FormLook, probe: McpProbe, onPick: (FormPicker) -> Unit) {
    if (!look.rows.account && !look.rows.tools) return
    Group {
        if (look.rows.account) {
            ValueRow("Runs as", accountLine(form.account)) { onPick(FormPicker.Account) }
        }
        if (look.rows.account && look.rows.tools) Hairline()
        if (look.rows.tools) {
            ValueRow("May use", toolsValue(form.tools, probe.names)) { onPick(FormPicker.Tools) }
        }
    }
}

// A new routine asks for a name only once its instructions have given it one.
@Composable
private fun FormText(form: RoutineForm, new: Boolean, onChange: (RoutineForm) -> Unit) {
    Column(
        Modifier.padding(start = Tokens.listPad, end = Tokens.listPad, bottom = Tokens.sp8),
        verticalArrangement = Arrangement.spacedBy(Tokens.sp6)
    ) {
        TextField(
            form.prompt,
            { onChange(if (new) form.told(it) else form.copy(prompt = it)) },
            label = "What it does",
            placeholder = "What should it do each time?",
            minLines = PROMPT_LINES
        )
        if (!new || form.prompt.isNotBlank() || form.name.isNotEmpty()) {
            TextField(form.name, { onChange(form.copy(name = it)) }, label = "Name", singleLine = true)
        }
    }
}

@Composable
private fun ScheduleGroup(form: RoutineForm, onChange: (RoutineForm) -> Unit, onPick: (FormPicker) -> Unit) {
    Group {
        val words = if (form.kind == CUSTOM) describeSchedule(form.custom) else null
        ChoiceSetting("Repeats", repeatChoices(form), form.kind, words) { onChange(form.copy(kind = it)) }
        if (form.kind == "weekly") {
            Hairline()
            ValueRow("Day", dayName(DAYS.indexOf(form.day))) { onPick(FormPicker.Day) }
        }
        if (form.kind != "hourly" && form.kind != CUSTOM) {
            Hairline()
            ValueRow("Time", form.time) { onPick(FormPicker.Time) }
        }
    }
}

@Composable
private fun ValueRow(title: String, value: String, onClick: () -> Unit) =
    SettingsRow(title, value = value, onClick = onClick)

private fun dayName(i: Int) = DAY_NAMES[i].removeSuffix("s")

@Composable
private fun DaySheet(day: String, onPick: (String) -> Unit, onDismiss: () -> Unit) {
    Sheet(onDismiss, "Day", padded = false) {
        Group {
            // Monday first, Sunday (0) last.
            List(DAYS_PER_WEEK) { (it + 1) % DAYS_PER_WEEK }.forEachIndexed { row, i ->
                if (row > 0) Hairline()
                ChoiceRow(dayName(i), checked = DAYS[i] == day, onClick = {
                    onPick(DAYS[i])
                    onDismiss()
                })
            }
        }
    }
}

@Composable
private fun RoutineTime(time: String, onPick: (String) -> Unit, onDismiss: () -> Unit) {
    val (hour, minute) = time.split(":").map { it.toInt() }
    TimeDialog("Time", hour, minute, "Set", "Cancel", { h, m ->
        onPick("%02d:%02d".format(h, m))
        onDismiss()
    }, onDismiss, onDismiss)
}
