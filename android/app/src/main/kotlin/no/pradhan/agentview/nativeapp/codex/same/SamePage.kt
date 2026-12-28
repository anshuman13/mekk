package no.pradhan.agentview.nativeapp.codex.same

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.Checkbox
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.Panel
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.aboveSnacks
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.ReplyOps
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.Sending
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.overview.askPlace
import no.pradhan.agentview.nativeapp.codex.overview.shortPerson
import no.pradhan.agentview.nativeapp.codex.togglePick
import no.pradhan.agentview.nativeapp.net.Drafts

const val SAME_ROUTE = "same:"

// Closes a request without a reply, as it was solved in another way.
internal const val TAKEN_CARE = "Taken care of"

internal class SameActs(val replies: ReplyOps, val tasks: TaskActions)

// The reply everybody gets and the people it goes to. After Send it shows who got it, also when it is opened again.
@Composable
internal fun SamePage(hub: Hub, st: CodexState, route: String, acts: SameActs, onBack: () -> Unit) {
    val now = remember(st.items, route) {
        sameRows(st.items, System.currentTimeMillis()).firstOrNull { it.key == route }
    }
    val desk = hub.replies.same
    val going = desk.of(route)
    val typed = rememberTyped(hub, route, going)
    val rows = going?.group ?: now
    if (rows == null) {
        Column(Modifier.fillMaxSize()) {
            PageHeader("One reply", onBack = onBack)
            EmptyState("Nobody waits for this reply")
        }
        return
    }
    var left by rememberSaveable(route) { mutableStateOf(emptySet<String>()) }
    Column(Modifier.fillMaxSize()) {
        PageHeader(rows.group.same.name, onBack = onBack)
        LazyColumn(Modifier.weight(1f)) {
            item(key = "reply") { TheReply(rows.group.same, typed.takeIf { going == null && !hub.readOnly }, going) }
            if (going == null) {
                items(rows.send, key = { it.key }) { r ->
                    PersonTick(r, askPlace(r), r.key !in left, { left = togglePick(left, r.key) })
                }
                items(rows.more, key = { it.key }) { PersonTick(it, "Asks for more") }
            } else {
                items(going.rows, key = { it.key }) { PersonSent(it, hub.replies.wait.of(it.key)) }
                item(key = "stays") { Stays(going.rows, hub) }
            }
        }
        ButtonRow(Modifier.aboveSnacks(hub.shell.snackFloor).padding(vertical = Tokens.sp6)) {
            val ops = remember(hub, acts) { SameSend(hub.replies.wait, acts.replies, hub.codex) }
            if (going == null) {
                AnswerButtons(rows, left, typed.over(rows.group.same.reply).trim(), hub, acts, ops)
            } else {
                val again = { failed: List<Row> -> ops.send(failed, going.reply) }
                SentButton(going, hub, { ops.undo(desk, going) }, again, Modifier.weight(1f))
            }
        }
    }
}

// Both are for those who are ticked.
@Composable
private fun RowScope.AnswerButtons(
    rows: SameRows,
    left: Set<String>,
    reply: String,
    hub: Hub,
    acts: SameActs,
    ops: SameSend
) {
    val (out, to) = rows.send.partition { it.key in left }
    val can = !hub.readOnly && to.isNotEmpty()
    val who = if (to.size == 1) "Send to 1 person" else "Send to ${to.size} people"
    Button(TAKEN_CARE, { acts.tasks.takenCare(to) }, Modifier.weight(1f), enabled = can)
    Button(who, {
        hub.replies.same.add(SentTogether(rows, reply, to, out))
        ops.send(to, reply, out)
    }, Modifier.weight(1f), ButtonVariant.Filled, enabled = can && reply.isNotEmpty())
}

// typed is null where it can't be changed.
@Composable
private fun TheReply(same: SameAsk, typed: TypedReply?, going: SentTogether?) = Column(
    Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp8),
    verticalArrangement = Arrangement.spacedBy(Tokens.sp8)
) {
    Text(same.ask, style = Type.headline, color = palette.fg)
    Panel {
        Text("Each of them gets this", style = Type.meta, color = palette.fgMuted)
        if (typed == null) {
            Text(going?.reply ?: same.reply, style = Type.body, color = palette.fg)
        } else {
            TextField(typed.over(same.reply), typed::type, placeholder = "Write a reply")
        }
    }
}

// The reply as you changed it, kept until it is on its way, so Undo finds it in the field again.
private class TypedReply(private val drafts: Drafts, private val key: String) {
    private var text by mutableStateOf(drafts.get(key).ifEmpty { null })

    fun over(reply: String) = text ?: reply

    fun type(new: String) {
        text = new
        drafts.set(key, new)
    }

    fun forget() {
        text = null
        drafts.set(key, "")
    }
}

@Composable
private fun rememberTyped(hub: Hub, route: String, going: SentTogether?): TypedReply {
    val typed = remember(route) { TypedReply(hub.drafts, route) }
    LaunchedEffect(route) { if (hub.replies.same.forgetDone(route)) typed.forget() }
    val out = going != null && going.rows.none { hub.replies.wait.of(it.key) is Sending.Waits }
    LaunchedEffect(out) { if (out) typed.forget() }
    return typed
}

// onTick is null for a request the reply does not answer in full.
@Composable
private fun PersonTick(r: Row, line: String, ticked: Boolean = false, onTick: (() -> Unit)? = null) = Checkbox(
    ticked,
    { onTick?.invoke() },
    shortPerson(r),
    Modifier.padding(horizontal = Tokens.listPad),
    hint = if (line == "DM") "Direct message" else line,
    enabled = onTick != null
)

@Composable
private fun PersonSent(r: Row, step: Sending?) = ListRow(shortPerson(r), trailing = {
    Text(sameState(step), style = Type.meta, color = if (step is Sending.Failed) palette.err else palette.fgMuted)
})

private fun failedOf(rows: List<Row>, hub: Hub) = rows.filter { hub.replies.wait.of(it.key) is Sending.Failed }

@Composable
private fun Stays(rows: List<Row>, hub: Hub) {
    val line = staysLine(failedOf(rows, hub).map(::shortPerson)) ?: return
    Text(line, Modifier.padding(Tokens.listPad), style = Type.body, color = palette.fgMuted)
}

@Composable
private fun SentButton(
    sent: SentTogether,
    hub: Hub,
    onUndo: () -> Unit,
    onRetry: (List<Row>) -> Unit,
    modifier: Modifier = Modifier
) {
    val failed = failedOf(sent.rows, hub)
    when {
        sent.rows.any { hub.replies.wait.of(it.key) is Sending.Waits } -> Button("Undo", onUndo, modifier)
        failed.isNotEmpty() -> Button("Retry", { onRetry(failed) }, modifier, ButtonVariant.Filled)
    }
}
