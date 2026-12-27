package no.pradhan.agentview.nativeapp.codex.board

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.DoneRing
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextDialog
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.showDesignOf
import no.pradhan.agentview.nativeapp.codex.Row as ItemRow

// Under the description of a task: its subtasks, and the sketches and chats that belong to it.

private val headStyle @Composable get() = Type.callout.copy(fontWeight = FontWeight.SemiBold)

@Composable
private fun PartName(label: String, onAdd: (() -> Unit)?, count: (@Composable RowScope.() -> Unit)?) = Row(
    Modifier.fillMaxWidth().padding(start = Tokens.headPad, top = Tokens.sp2, end = Tokens.sp2)
        .heightIn(min = Tokens.touch),
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp2)
) {
    val name = if (count == null) label else "$label ·"
    Text(name, Modifier.semantics { heading() }, style = headStyle, color = palette.fgQuiet)
    count?.invoke(this)
    Spacer(Modifier.weight(1f))
    if (onAdd != null) IconBtn("add", "New sub-task", onAdd, tint = palette.fgQuiet, iconSize = Tokens.icon)
}

@Composable
internal fun Subtasks(hub: Hub, card: ItemRow, rows: BoardRows, act: BoardActions, onOpen: (ItemRow) -> Unit) {
    var naming by remember { mutableStateOf(false) }
    val under = rows.subtasks(card)
    if (hub.readOnly && under.isEmpty()) return
    val count: @Composable RowScope.() -> Unit = {
        val done = progressOf(under)
        DoneRing(done.done.toFloat() / done.total, Modifier.padding(horizontal = Tokens.gapXs))
        Text("${done.done}/${done.total}", style = headStyle, color = palette.fgQuiet)
    }
    PartName("Sub-tasks", { naming = true }.takeUnless { hub.readOnly }, count.takeIf { under.isNotEmpty() })
    under.forEach { row -> TaskRow(row, { onOpen(row) }) }
    if (naming) {
        TextDialog("New sub-task", "", "Add", { name ->
            naming = false
            act.addSubtask(card, name, rows)
        }, { naming = false })
    }
}

// The sketches in the text of the task, and the chats that drew them.
@Composable
internal fun Resources(work: TaskWork) {
    val sketches = work.text.slots.mapNotNull { (it as? Slot.Link)?.part as? TextPart.Sketch }.distinctBy { it.key }
    if (sketches.isEmpty()) return
    val store by work.hub.store.state.collectAsStateWithLifecycle()
    val chats = sketches.mapNotNull { work.sketches[it.key].shown?.sketch?.chat }.distinct()
    PartName("Resources", null) { Text("${sketches.size + chats.size}", style = headStyle, color = palette.fgQuiet) }
    sketches.forEach { part ->
        val drawn = work.sketches[part.key].shown?.sketch?.name.orEmpty()
        val name = drawn.ifEmpty { part.name }.ifEmpty { part.screen }
        Resource("sketch", "Sketch: $name") { work.larger = part.key }
    }
    chats.forEach { chat ->
        val title = store.live.firstOrNull { it.sessionId == chat || it.id == chat }?.title.orEmpty()
        Resource("bubble", if (title.isEmpty()) "Chat" else "Chat: $title") { work.hub.showDesignOf(chat) }
    }
}

@Composable
private fun Resource(icon: String, text: String, onOpen: () -> Unit) =
    MarkRow(text, onOpen, mark = { TileworkIcon(icon, null, Tokens.icon, tint = palette.fgMuted) })
