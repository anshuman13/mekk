package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.RoundBtn
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.aboveSnacks
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.board.look.Tab
import no.pradhan.agentview.nativeapp.codex.Row as ItemRow

// Makes the task that was written and shows the Board where it stands.
private fun make(hub: Hub, act: BoardActions): ItemRow? {
    val (place, task) = hub.board to hub.board.new
    val column = task.column
    val profile = hub.codexFilter.value.takeIf { it != "all" } ?: "work"
    return act.add(task, profile)?.also {
        task.clear()
        if (!place.look.tab.has(column)) place.show(place.look.copy(tab = Tab.All))
        place.tasks.requestScrollToItem(0)
    }
}

// The page of a task that is not made yet. What sets the task stays at the bottom, also over the keyboard.
@Composable
internal fun NewTaskPage(
    hub: Hub,
    api: BoardApi,
    act: BoardActions,
    projects: List<String>,
    onBack: () -> Unit,
    onOpen: (ItemRow) -> Unit
) {
    val task = hub.board.new
    val work = remember(task) {
        val sketches = TaskSketches(api, { null }, { task.project })
        TaskWork(hub, api, TaskText({ task.text }, task::text), sketches, null, task.uploads) {}
    }
    // The task's own chat draws, so the task is made first.
    val draw: () -> Unit = {
        val asked = work.first.text.trim()
        work.first.refused = task.waitsFor
        if (task.waitsFor == null) {
            make(hub, act)?.let { row ->
                hub.board.drawIn(row.id, asked)
                onOpen(row)
            }
        }
    }
    TaskOver(work, draw) {
        val round = RoundedCornerShape(topStart = Tokens.radiusRoundSheet, topEnd = Tokens.radiusRoundSheet)
        Column(Modifier.fillMaxSize().clip(round).background(palette.containerLow)) {
            NewTaskTop(task.waitsFor == null, onBack) { if (make(hub, act) != null) onBack() }
            val (head, body) = remember { FocusRequester() to FocusRequester() }
            Column(
                Modifier.weight(1f).verticalScroll(rememberScrollState())
                    .padding(horizontal = Tokens.headPad, vertical = Tokens.sp4),
                verticalArrangement = Arrangement.spacedBy(Tokens.sp4)
            ) {
                TitleField(task.title, task::title, false, { body.requestFocus() }, head, focus = true)
                TaskBody(work, body)
                Resources(work)
            }
            TaskProps(
                Choice(task.column, task::column),
                Choice(task.project, task::project),
                projects,
                Modifier.padding(vertical = Tokens.sp6),
                all = false
            )
            NewTaskTools(work)
        }
    }
}

@Composable
private fun NewTaskTop(ready: Boolean, onClose: () -> Unit, onMake: () -> Unit) = Row(
    Modifier.fillMaxWidth().padding(start = Tokens.headPad, top = Tokens.headPad, end = Tokens.headPad)
        .padding(bottom = Tokens.sp4),
    verticalAlignment = Alignment.CenterVertically
) {
    RoundBtn("close", "Close", onClose)
    Box(Modifier.weight(1f), contentAlignment = Alignment.Center) {
        Text(
            "New task",
            Modifier.semantics { heading() },
            style = Type.body.copy(fontWeight = FontWeight.Medium),
            color = palette.fg
        )
    }
    RoundBtn("arrow-up", "Create task", onMake, enabled = ready)
}

@Composable
private fun NewTaskTools(work: TaskWork) {
    val images = rememberTaskImages(work)
    Row(
        Modifier.fillMaxWidth().background(palette.raised).aboveSnacks(work.hub.shell.snackFloor)
            .heightIn(min = Tokens.buttonMd).padding(horizontal = Tokens.sp4),
        verticalAlignment = Alignment.CenterVertically
    ) {
        IconBtn("sketch", "Link a sketch", { work.linking = Linking() }, tint = palette.fg)
        IconBtn("pen", "Draw a sketch", work.first::show, tint = palette.fg)
        Box(Modifier.width(Tokens.hairline).height(Tokens.iconMd).background(palette.borderStrong))
        IconBtn("picture", "Add image", images.choosePhoto, tint = palette.fg)
    }
}
