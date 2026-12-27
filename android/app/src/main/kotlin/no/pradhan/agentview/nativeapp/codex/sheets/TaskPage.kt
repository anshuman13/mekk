package no.pradhan.agentview.nativeapp.codex.sheets

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.input.ImeAction
import io.github.anshuman13.tilework.InlineField
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.PropChip
import io.github.anshuman13.tilework.PropPanel
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.ChangedElsewhere
import no.pradhan.agentview.nativeapp.codex.HeldField
import no.pradhan.agentview.nativeapp.codex.NOT_MINE
import no.pradhan.agentview.nativeapp.codex.ReplyOps
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.addCheck
import no.pradhan.agentview.nativeapp.codex.board.TitleField
import no.pradhan.agentview.nativeapp.codex.checkItems
import no.pradhan.agentview.nativeapp.codex.overview.asked
import no.pradhan.agentview.nativeapp.codex.plan.shortLength
import no.pradhan.agentview.nativeapp.codex.profileLabel
import no.pradhan.agentview.nativeapp.codex.shownTitle
import no.pradhan.agentview.nativeapp.codex.tasks.Repeat
import no.pradhan.agentview.nativeapp.codex.tasks.editedText
import no.pradhan.agentview.nativeapp.codex.tasks.estimateOf
import no.pradhan.agentview.nativeapp.codex.tasks.isClosed
import no.pradhan.agentview.nativeapp.codex.tasks.isRepeat
import no.pradhan.agentview.nativeapp.codex.tasks.noteMarkdown
import no.pradhan.agentview.nativeapp.codex.tasks.noteOf
import no.pradhan.agentview.nativeapp.codex.tasks.repeatWords
import no.pradhan.agentview.nativeapp.codex.tasks.taskLate
import no.pradhan.agentview.nativeapp.codex.tasks.textToEdit
import no.pradhan.agentview.nativeapp.codex.tasks.titleEdit
import no.pradhan.agentview.nativeapp.codex.tasks.waitsForAnswer
import no.pradhan.agentview.nativeapp.codex.tasks.whenWords
import no.pradhan.agentview.nativeapp.codex.toggleCheck
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.Markdown
import no.pradhan.agentview.nativeapp.ui.RingState
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.RowText
import no.pradhan.agentview.nativeapp.ui.WhereHeader

const val TASK_ROUTE = "task:"

// A task's page: the title, its facts as chips, the note, the steps, the message that asked for it with the reply
// (TaskAsk.kt) and what happened. Move and Done are at the bottom, the rest is in the menu (TaskChoices.kt).

// The title and the text are typed locally and saved when the page is left (HeldText.kt).
internal class TaskDraft(val title: HeldField, val text: HeldField) {
    val clash get() = title.clash || text.clash

    fun save() {
        title.save()
        text.save()
    }
}

// The task and what is typed in it. latest is the row as it is saved.
internal class TaskCtx(
    val hub: Hub,
    val row: Row,
    val draft: TaskDraft,
    val now: Long,
    val actions: TaskActions,
    val replies: ReplyOps,
    val to: TaskMoves
) {
    val latest get() = hub.codex.current(row)
    val fixed get() = hub.readOnly || isClosed(row)

    // Changes one text at once, with Undo, and what is typed in its field with it.
    fun rewrite(field: HeldField, column: String, said: String, edit: (String) -> String) {
        draft.save()
        val text = latest.str(column).orEmpty()
        if (edit(text) == text) return
        actions.change(latest, mapOf(column to edit(text)), said)
        field.rewritten(edit)
    }

    // Leaves the page with what was done to the task.
    fun leave(run: (Row) -> Unit) {
        draft.save()
        to.back()
        run(latest)
    }
}

// What leads out of the page. meeting is the one it came from, people whom it can wait on.
internal class TaskMoves(
    val back: () -> Unit,
    val give: (Row) -> Unit,
    val meeting: Row?,
    val people: List<String>,
    val source: TaskSourceLink?,
    val open: (Row) -> Unit
)

internal class TaskSourceLink(val label: String, val icon: String, val open: () -> Unit)

internal enum class TaskChoice { Move, Length, Repeat, Person, Profile, Delete }

@Composable
internal fun TaskPage(c: TaskCtx) = Column(Modifier.fillMaxSize()) {
    var choosing by remember(c.row.key) { mutableStateOf<TaskChoice?>(null) }
    val open = { choice: TaskChoice -> choosing = choice }
    LeaveTask(c)
    WhereHeader("checklist", "Tasks", c.to.back, if (c.fixed) null else ({ RoundMore { TaskMenu(c, it, open) } }))
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).imePadding().padding(bottom = Tokens.sp16)) {
        TaskTitle(c)
        TaskChips(c, open)
        Verdict(c)
        // What a person wrote stands with who asked.
        if (!asked(c.row) || noteOf(c.draft.text.typed).isEmpty()) TaskNote(c)
        TaskSteps(c)
        AskedBy(c)
        TaskActivity(c)
    }
    FootButtons(c.hub.shell.snackFloor) { if (!c.hub.readOnly) TaskButtons(c) { open(TaskChoice.Move) } }
    choosing?.let { TaskChoices(it, c) { choosing = null } }
}

// What was typed is saved as the page goes, unless it was changed elsewhere meanwhile.
@Composable
private fun LeaveTask(c: TaskCtx) {
    val now by rememberUpdatedState(c)
    DisposableEffect(c.row.key) {
        onDispose {
            now.draft.save()
            if (now.draft.clash) now.actions.say("Not saved, changed elsewhere. Your text is kept in the task.")
        }
    }
}

internal val InPage = Modifier.fillMaxWidth().padding(horizontal = Tokens.headPad)

// The estimate at the end of the title is not in its field.
@Composable
private fun TaskTitle(c: TaskCtx) {
    val title = c.draft.title
    var typed by remember(c.row.key) { mutableStateOf(titleEdit(title.typed)) }
    val shown = typed.follow(title.typed)
    val focus = remember { FocusRequester() }
    val keys = LocalFocusManager.current
    Column(InPage) {
        TitleField(
            shown.text.ifEmpty { if (c.fixed) shownTitle(c.row) else "" },
            {
                typed = shown.copy(text = it)
                title.type(typed.title)
            },
            c.fixed,
            { keys.clearFocus() },
            focus
        )
        ChangedElsewhere(title)
    }
}

@Composable
private fun TaskChips(c: TaskCtx, open: (TaskChoice) -> Unit) {
    val row = c.row
    fun tap(choice: TaskChoice) = { open(choice) }.takeUnless { c.fixed }
    PropPanel(Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp4)) {
        val late = palette.err.takeIf { taskLate(row, c.now) }
        PropChip(
            whenWords(row.at, c.now),
            icon = "calendar",
            tint = late,
            set = row.at != null,
            onClick = tap(TaskChoice.Move)
        )
        val min = estimateOf(c.draft.title.typed)
        PropChip(
            min?.let(::shortLength) ?: "Length",
            icon = "clock",
            set = min != null,
            onClick = tap(TaskChoice.Length)
        )
        val who = row.str("assignee")?.trim().orEmpty()
        PropChip(who.ifEmpty { "You" }, icon = "person", onClick = tap(TaskChoice.Person))
        PropChip(profileLabel(row.profile), icon = "folder", onClick = tap(TaskChoice.Profile))
        if (isRepeat(c.draft.text.typed)) {
            PropChip(repeatWords(c.draft.text.typed), icon = "sync", onClick = tap(TaskChoice.Repeat))
        }
    }
}

// A tap edits it in place, and a link in it opens.
@Composable
internal fun TaskNote(c: TaskCtx, modifier: Modifier = Modifier.padding(horizontal = Tokens.headPad)) {
    val text = c.draft.text
    val note = noteOf(text.typed)
    var editing by remember(c.row.key) { mutableStateOf(false) }
    val write = modifier.fillMaxWidth()
        .clickable(enabled = !c.fixed, onClickLabel = "Edit note") { editing = true }.padding(vertical = Tokens.sp4)
    when {
        editing -> OpenField(
            textToEdit(text.typed),
            { text.type(editedText(text.typed, it)) },
            "Note",
            modifier.fillMaxWidth(),
            onLeave = { editing = false }
        )
        note.isNotEmpty() -> Markdown(noteMarkdown(note), write)
        !c.fixed -> Text("Add a note", write, style = Type.body, color = palette.fgMuted)
    }
    ChangedElsewhere(text, modifier)
}

// A field that takes the focus when it opens and reports when it loses it. With onDone the keyboard has Done.
@Composable
private fun OpenField(
    value: String,
    onType: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    onDone: (() -> Unit)? = null,
    onLeave: () -> Unit
) {
    val focus = remember { FocusRequester() }
    var had by remember { mutableStateOf(false) }
    LaunchedEffect(focus) { focus.requestFocus() }
    InlineField(
        value,
        onType,
        placeholder,
        modifier.focusRequester(focus).onFocusChanged {
            if (had && !it.isFocused) onLeave()
            had = it.isFocused
        },
        placeholder = placeholder,
        keyboardOptions = if (onDone == null) KeyboardOptions.Default else KeyboardOptions(imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { onDone?.invoke() })
    )
}

@Composable
private fun TaskSteps(c: TaskCtx) {
    val text = c.draft.text
    val steps = checkItems(text.typed)
    if (steps.isEmpty() && c.fixed) return
    var adding by remember(c.row.key) { mutableStateOf(false) }
    GroupName("Steps", first = true)
    steps.forEachIndexed { i, step ->
        val tick = { if (!c.fixed) text.type(toggleCheck(text.typed, i)) }
        val ink = if (step.done) palette.fgMuted else palette.fg
        val label = AnnotatedString(step.label, SpanStyle(color = ink))
        ItemRow(label, tick, RowLead.Ring(if (step.done) RingState.Done else RingState.Task), low = true)
    }
    if (c.fixed) return
    if (adding) {
        StepField(text) { adding = false }
    } else {
        val lead = @Composable { TileworkIcon("add", null, Tokens.icon, tint = palette.fgMuted) }
        ListRow("Add a step", leading = lead, muted = true, compact = true, onClick = { adding = true })
    }
}

// Done on the keyboard adds the step and stays for the next one; an empty one closes the field.
@Composable
private fun StepField(text: HeldField, onLeave: () -> Unit) {
    var label by remember { mutableStateOf("") }
    val focus = LocalFocusManager.current
    val add = {
        text.type(addCheck(text.typed, label))
        label = ""
    }
    OpenField(
        label,
        { label = it.replace('\n', ' ') },
        "Step",
        Modifier.fillMaxWidth().padding(start = RowText, end = Tokens.headPad),
        onDone = { if (label.isBlank()) focus.clearFocus() else add() },
        onLeave = {
            add()
            onLeave()
        }
    )
}

// Mordin found it and you have not said yet that it is yours.
internal fun toConfirm(row: Row) = (row.status == "suggested" && !waitsForAnswer(row)) || row.status == "unassigned"

@Composable
private fun TaskButtons(c: TaskCtx, onMove: () -> Unit) {
    when {
        isClosed(c.row) -> FootButton("Not done", { c.actions.reopen(c.latest) })
        toConfirm(c.row) -> {
            FootButton("Not mine", { c.leave { c.actions.dismiss(it, NOT_MINE) } })
            FootButton("Add to my tasks", { c.actions.accept(c.latest) }, filled = true)
        }
        c.row.status == "note" -> FootButton("Make it a task", { c.actions.toTask(c.latest) }, filled = true)
        else -> {
            FootButton("Move", onMove)
            FootButton("Done", {
                c.draft.save()
                c.actions.done(c.latest)
            }, filled = true)
        }
    }
}
