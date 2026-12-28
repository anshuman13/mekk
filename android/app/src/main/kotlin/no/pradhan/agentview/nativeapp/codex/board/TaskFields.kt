package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import io.github.anshuman13.tilework.InlineField
import io.github.anshuman13.tilework.PickItem
import io.github.anshuman13.tilework.Picker
import io.github.anshuman13.tilework.PropChip
import io.github.anshuman13.tilework.PropPanel
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.chat.composer.Attach
import no.pradhan.agentview.nativeapp.chat.composer.KeyboardImages
import no.pradhan.agentview.nativeapp.chat.composer.rememberAttach

// The title, as many lines as it needs. Next on the keyboard goes on to the description. With focus the cursor is in it
// when the page opens empty.
@Composable
internal fun TitleField(
    title: String,
    onType: (String) -> Unit,
    readOnly: Boolean,
    onNext: () -> Unit,
    asks: FocusRequester,
    focus: Boolean = false,
    hint: String = "Task title"
) {
    val place = Modifier.fillMaxWidth()
    if (readOnly) {
        val name = title.ifBlank { "Untitled" }
        return Text(name, place.semantics { heading() }, style = Type.pageTitle, color = palette.fgStrong)
    }
    if (focus) LaunchedEffect(asks) { if (title.isEmpty()) asks.requestFocus() }
    InlineField(
        title,
        { onType(it.replace('\n', ' ')) },
        "Title",
        place.focusRequester(asks),
        placeholder = hint,
        style = Type.pageTitle,
        keyboardOptions = KeyboardOptions(KeyboardCapitalization.Sentences, imeAction = ImeAction.Next),
        keyboardActions = KeyboardActions(onNext = { onNext() }),
        inset = Tokens.sp2,
        color = palette.fgStrong
    )
}

// What a chip shows, and what a pick does; without it nothing may change.
internal class Choice<T>(val now: T, val pick: ((T) -> Unit)?)

private enum class Picks { All, Status, Project }

private const val STATUS_ROW = "status"

// The status and the project of a task, each with its picker, and all of them behind the plus. A subtask has no
// project of its own, so project is null.
@Composable
internal fun TaskProps(
    status: Choice<Column>,
    project: Choice<String?>?,
    projects: List<String>,
    modifier: Modifier = Modifier,
    all: Boolean = true
) {
    var open by remember { mutableStateOf<Picks?>(null) }
    val plus = { open = Picks.All }.takeIf { all && status.pick != null }
    PropPanel(modifier.padding(horizontal = Tokens.sp6), plus) {
        val column = status.now
        val pickStatus = { open = Picks.Status }.takeIf { status.pick != null }
        PropChip(column.label, icon = column.mark, tint = column.tint(), onClick = pickStatus)
        if (project != null && (project.now != null || project.pick != null)) {
            val pickProject = { open = Picks.Project }.takeIf { project.pick != null }
            PropChip(project.now ?: "Project", icon = PROJECT_ICON, set = project.now != null, onClick = pickProject)
        }
    }
    val close = { open = null }
    when (open) {
        Picks.All -> {
            val rows = listOf(statusItem(status.now).let { PickItem(STATUS_ROW, it.label, it.icon, it.tint) }) +
                listOfNotNull(project?.let { projectItem(it.now.orEmpty(), heading = "Project") })
            val pick = { row: String -> open = if (row == STATUS_ROW) Picks.Status else Picks.Project }
            Picker("Properties", rows, emptySet(), pick, close)
        }
        Picks.Status -> StatusPicker(status.now, { status.pick?.invoke(it) }, close)
        Picks.Project -> ProjectPicker(projects, project?.now, { project?.pick?.invoke(it) }, close)
        null -> Unit
    }
}

@Composable
internal fun rememberTaskImages(work: TaskWork): Attach = rememberAttach(
    work.hub,
    { work.adding += it },
    send = { name, mime, bytes ->
        val path = work.api.addImage(name, mime, bytes)
        path.onFailure { work.hub.notify("Could not add the image. The task is as it was.") }
        path.getOrNull()?.let { imageLine(name, it) }
    },
    onPath = work::add
)

// The description: a field for each run of text, with the sketches and images between them. first gets the focus after
// the title.
@Composable
internal fun ColumnScope.TaskBody(work: TaskWork, first: FocusRequester) {
    val images = rememberTaskImages(work)
    val slots = work.text.slots
    val bare = slots.none { if (it is Slot.Field) it.text.isNotEmpty() else !it.isSketch }
    KeyboardImages({ uri, mime -> if (!work.readOnly) images.image(uri, mime) }) {
        Column(Modifier.fillMaxWidth()) {
            slots.forEachIndexed { i, slot ->
                key(i) { SlotPart(work, i, slot, slots.getOrNull(i - 1).isSketch, bare, first) }
            }
        }
    }
    if (work.adding > 0) Text("Adding the image…", style = Type.subheadline, color = palette.fgMuted)
}

private val Slot?.isSketch get() = this is Slot.Link && part is TextPart.Sketch

// A sketch shows among the resources, so an empty field after one would be a gap.
@Composable
private fun SlotPart(work: TaskWork, i: Int, slot: Slot, afterSketch: Boolean, bare: Boolean, first: FocusRequester) {
    val empty = slot is Slot.Field && slot.text.isEmpty()
    val gap = remember { empty && afterSketch }
    if (gap && empty) return
    when (slot) {
        is Slot.Field -> TextSlot(work, i, slot, bare && i == 0, first.takeIf { i == 0 })
        is Slot.Link -> LinkSlot(work, i, slot.part)
    }
}

@Composable
private fun TextSlot(work: TaskWork, i: Int, slot: Slot.Field, bare: Boolean, focus: FocusRequester?) {
    if (work.readOnly) {
        if (slot.text.isNotEmpty()) Text(slot.text, style = Type.body, color = palette.fg)
        return
    }
    val last = i == work.text.slots.lastIndex
    InlineField(
        slot.text,
        { work.text.type(i, it) },
        "Description",
        Modifier.fillMaxWidth().heightIn(min = if (last) Tokens.touch else Tokens.sp12)
            .then(if (focus == null) Modifier else Modifier.focusRequester(focus)),
        placeholder = if (bare) "Description..." else "",
        keyboardOptions = KeyboardOptions(KeyboardCapitalization.Sentences),
        onCaret = { work.text.caretAt(i, it) }
    )
}

@Composable
private fun LinkSlot(work: TaskWork, i: Int, part: TextPart) = when (part) {
    is TextPart.Image -> ImageFigure(work, i, part)
    // The sketches are among the resources of the task.
    is TextPart.Sketch, is TextPart.Plain -> Unit
}
