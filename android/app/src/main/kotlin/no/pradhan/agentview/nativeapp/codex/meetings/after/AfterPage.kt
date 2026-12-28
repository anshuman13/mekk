package no.pradhan.agentview.nativeapp.codex.meetings.after

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.platform.LocalUriHandler
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuEntries
import io.github.anshuman13.tilework.MenuEntry
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.color
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.flow.first
import no.pradhan.agentview.nativeapp.chat.buildpage.said
import no.pradhan.agentview.nativeapp.chat.chats.line
import no.pradhan.agentview.nativeapp.codex.HeldField
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.firstName
import no.pradhan.agentview.nativeapp.codex.jobs.told
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.meetings.ActionMenu
import no.pradhan.agentview.nativeapp.codex.meetings.ActionRow
import no.pradhan.agentview.nativeapp.codex.meetings.FactChips
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingCtx
import no.pradhan.agentview.nativeapp.codex.meetings.NoteActions
import no.pradhan.agentview.nativeapp.codex.meetings.NotesField
import no.pradhan.agentview.nativeapp.codex.meetings.OneLineSheet
import no.pradhan.agentview.nativeapp.codex.meetings.Others
import no.pradhan.agentview.nativeapp.codex.meetings.deleteNotes
import no.pradhan.agentview.nativeapp.codex.meetings.displayName
import no.pradhan.agentview.nativeapp.codex.meetings.docLinks
import no.pradhan.agentview.nativeapp.codex.meetings.heldTime
import no.pradhan.agentview.nativeapp.codex.meetings.libraryEntry
import no.pradhan.agentview.nativeapp.codex.meetings.makeAction
import no.pradhan.agentview.nativeapp.codex.meetings.othersOf
import no.pradhan.agentview.nativeapp.codex.meetings.raiseEntries
import no.pradhan.agentview.nativeapp.codex.meetings.rememberNotes
import no.pradhan.agentview.nativeapp.codex.meetings.taskWithUndo
import no.pradhan.agentview.nativeapp.codex.meetings.yourActions
import no.pradhan.agentview.nativeapp.codex.needs.decisionsOf
import no.pradhan.agentview.nativeapp.codex.overview.actionsOf
import no.pradhan.agentview.nativeapp.codex.pinText
import no.pradhan.agentview.nativeapp.codex.pinsOf
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.WhereHeader

// The page of a meeting that is over: the summary, the tasks to approve, what was decided and what others do, then the
// way to what was said and to your notes. Without a summary it says why, over your notes.

// The tasks to approve, and those of them with a tick.
internal class Ticks(val tasks: List<Row>, val on: List<Row>)

// The meeting as its page and the pages behind it show it. look is the one that runs.
internal class AfterView(
    val all: List<Row>,
    val ticks: Ticks,
    val look: Look?,
    val nothing: Boolean,
    val notes: HeldField
)

@Composable
internal fun rememberAfter(c: MeetingCtx): AfterView {
    val state = c.hub.after
    val looks by state.looks.collectAsStateWithLifecycle()
    val off by state.off.collectAsStateWithLifecycle()
    val key = c.m.key
    val all = remember(c.st.items, key) { actionsOf(c.st.items, c.m) }
    TellOpen(state, key)
    val tasks = toApprove(all)
    val ticks = Ticks(tasks, tasks.filter { it.key !in off[key].orEmpty() })
    return AfterView(all, ticks, looks.running[key], key in looks.nothing, rememberNotes(c.hub, c.m))
}

// decided is the decision it was opened at.
@Composable
internal fun AfterPage(c: MeetingCtx, decided: Int?) {
    val m = c.m
    val v = rememberAfter(c)
    val list = rememberLazyListState()
    val focus = remember { FocusRequester() }
    var changing by rememberSaveable(m.key) { mutableStateOf<String?>(null) }
    var sheet by rememberSaveable(m.key) { mutableStateOf<String?>(null) }
    val does = AfterDoes({ sheet = ASK }, { sheet = ADD }, { sheet = DELETE })
    LeadTo(m.key, list, decided)
    Column(Modifier.fillMaxSize()) {
        WhereHeader("calendar", "Meetings", c.to.back, { RoundMore { close -> AfterMenu(c, v, does, close) } })
        LazyColumn(Modifier.weight(1f).fillMaxWidth(), list, contentPadding = PaddingValues(bottom = Tokens.sp16)) {
            item(key = "head") {
                Column {
                    LargeTitle(meetingTitle(m))
                    FactChips(c, heldTime(m, c.now).orEmpty(), m.str("room")?.ifBlank { null })
                }
            }
            pins(c, v.all)
            whatIsKnown(c, v)
            approveSection(c, v.ticks) { changing = it.key }
            tasksSection(c, v.all)
            decidedSection(c, decided)
            othersSection(c, v.all)
            if (hasSummary(m)) waysOn(c) else notesSection(c, v, focus)
            links(c)
        }
        FootButtons(c.hub.shell.snackFloor) { if (!c.hub.readOnly) AfterButtons(c, v) }
    }
    ChangeOf(c, v.ticks, changing) { changing = null }
    when (sheet) {
        ASK -> AskSheet(c, v.all) { sheet = null }
        ADD -> OneLineSheet("Add a task", "Send the slides friday", { sheet = null }) { makeAction(c, it) }
        DELETE -> ConfirmDialog("Delete your notes?", "The summary stays.", "Delete", {
            deleteNotes(c, v.notes)
        }, onDismiss = { sheet = null })
    }
}

private const val ASK = "ask"
private const val ADD = "add"
private const val DELETE = "delete"
private const val DECIDED_KEY = "decided"

@Composable
private fun AfterButtons(c: MeetingCtx, v: AfterView) {
    val offers = !hasSummary(c.m) && v.look == null && v.notes.typed.isNotBlank()
    when {
        v.ticks.tasks.isNotEmpty() -> ApproveButtons(c, v.ticks)
        offers -> FootButton(LookPress.UseNotes.label, { lookPress(c, v, LookPress.UseNotes) }, filled = true)
    }
}

// Once, when the page was opened at a decision.
@Composable
private fun LeadTo(key: String, list: LazyListState, decided: Int?) {
    var leads by rememberSaveable(key) { mutableStateOf(decided != null) }
    LaunchedEffect(key) {
        if (!leads) return@LaunchedEffect
        leads = false
        snapshotFlow { list.layoutInfo.totalItemsCount }.first { it > 0 }
        while (list.layoutInfo.visibleItemsInfo.none { it.key == DECIDED_KEY } && list.canScrollForward) {
            list.scrollToItem(list.layoutInfo.visibleItemsInfo.last().index)
        }
        val at = list.layoutInfo.visibleItemsInfo.firstOrNull { it.key == DECIDED_KEY }
        if (at != null) list.animateScrollToItem(at.index)
    }
}

// The summary, or why there is none.
private fun LazyListScope.whatIsKnown(c: MeetingCtx, v: AfterView) {
    item(key = "untold") { Untold(c, untoldOf(v.all)) }
    if (!hasSummary(c.m)) return item(key = "missing") { NoSummary(c, v) }
    if (v.look != null) {
        item(key = "remaking") {
            Line(remakingLine(v.look), LookPress.Stop.label) { c.hub.after.stop(c.m) }
        }
    }
    item(key = "summary") { SummaryText(c, v.all) }
}

@Composable
private fun Line(text: String, action: String?, onAction: () -> Unit) = Banner(
    text,
    Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
    status = Status.Neutral,
    action = action,
    onAction = onAction
)

// The task you gave away last, until its message is copied. The words that were copied then stand in its place, so
// nothing is copied that you have not seen.
@Composable
private fun Untold(c: MeetingCtx, r: Row?) {
    val copy = rememberCopyMessage(c)
    var copied by rememberSaveable(c.m.key) { mutableStateOf<String?>(null) }
    if (r != null) {
        Line(untoldLine(r), "Copy a message".takeUnless { c.hub.readOnly }) { copied = copy(r) }
    } else {
        copied?.let { Line("Copied: $it", "Close") { copied = null } }
    }
}

// Gives the words it copied.
@Composable
internal fun rememberCopyMessage(c: MeetingCtx): (Row) -> String {
    val copyText = rememberCopyText()
    return { r ->
        val words = giveMessage(r, c.m, c.now)
        copyText(words, "Message")
        if (isUntold(r)) c.actions.edit(r, toldPatch(r))
        words
    }
}

@Composable
private fun NoSummary(c: MeetingCtx, v: AfterView) = Column {
    val says = missingSummary(c.m, v.look, v.nothing, v.notes.typed.isNotBlank())
    val pad = Modifier.padding(horizontal = Tokens.headPad, vertical = Tokens.sp2)
    if (says.failed) {
        Banner(says.line, pad, status = Status.Err)
    } else {
        Text(says.line, pad, style = Type.body, color = palette.fg)
    }
    if (c.hub.readOnly) return@Column
    ButtonRow(Modifier.padding(vertical = Tokens.sp4)) {
        // Making it from your notes is the button at the bottom.
        says.presses.filter { it != LookPress.UseNotes }.forEach { press ->
            Button(press.label, { lookPress(c, v, press) }, variant = ButtonVariant.Raised)
        }
    }
}

private fun lookPress(c: MeetingCtx, v: AfterView, press: LookPress) = when (press) {
    LookPress.Again -> c.hub.after.look(c.m, Look.Recording)
    LookPress.Stop -> c.hub.after.stop(c.m)
    LookPress.UseNotes -> {
        v.notes.save()
        c.hub.after.look(c.m, Look.Notes)
    }
}

// The sentences you keep at the top.
private fun LazyListScope.pins(c: MeetingCtx, all: List<Row>) =
    items(pinsOf(all, listOf(c.m)), key = { "pin-${it.key}" }) { r ->
        val act = !c.hub.readOnly
        ItemRow(pinText(r), {}, RowLead.Icon("pin"), wraps = true, menu = { close ->
            if (act) {
                MenuItem("Unpin", "pin", {
                    close()
                    c.ops.pins.unpin(r)
                })
            }
        })
    }

private fun LazyListScope.tasksSection(c: MeetingCtx, all: List<Row>) {
    val mine = yourActions(all).filter(::isMine)
    if (mine.isEmpty()) return
    item(key = "mine") { GroupName("Your tasks", first = true) }
    items(mine, key = { "mine-${it.key}" }) { ActionRow(it, c) }
}

// marked is the decision the page was opened at.
private fun LazyListScope.decidedSection(c: MeetingCtx, marked: Int?) {
    val said = decisionsOf(c.m)
    if (said.isEmpty()) return
    item(key = DECIDED_KEY) { GroupName("Decided", first = true) }
    itemsIndexed(said, key = { i, _ -> "decided-$i" }) { i, text ->
        val ground = if (i == marked) Modifier.background(palette.selected) else Modifier
        var open by remember(text) { mutableStateOf(false) }
        Box(ground) {
            ItemRow(text, { open = true }, RowLead.Icon("check"), wraps = true)
            Menu(open, { open = false }) { DecisionMenu(c, text) { open = false } }
        }
    }
}

@Composable
private fun DecisionMenu(c: MeetingCtx, text: String, close: () -> Unit) {
    val copyText = rememberCopyText()
    val act = !c.hub.readOnly
    val hear = { c.to.part(c.m, AfterPart.Transcript) }
    val raises = remember(c.st.meetings, c.m, text) { raiseEntries(c.hub, text, c.m, c.st.meetings, c.now) }
    val entries = listOfNotNull(
        libraryEntry(c.hub, text, c.m).takeIf { act },
        MenuEntry("Make a task", "add") { taskWithUndo(c, text) }.takeIf { act },
        MenuEntry("Hear where it was said", "comment", onClick = hear).takeIf { c.m.str("transcript") != "notes" },
        MenuEntry("Copy", "copy") { copyText(text, "Decision") }
    ) + raises.takeIf { act }.orEmpty()
    MenuEntries(entries, close)
}

// What you gave away and what they said they would do.
private fun LazyListScope.othersSection(c: MeetingCtx, all: List<Row>) {
    val given = all.filter(::isGiven)
    val said = othersOf(c.m)
    if (given.isEmpty() && said.isEmpty()) return
    item(key = "others") { GroupName("Others do", first = true) }
    items(given, key = { "given-${it.key}" }) { GivenRow(c, it) }
    itemsIndexed(said, key = { i, _ -> "said-$i" }) { _, o -> OtherRow(c, o) }
}

@Composable
private fun OtherRow(c: MeetingCtx, o: Others) {
    val copyText = rememberCopyText()
    ItemRow(
        o.what,
        { c.to.person(o.who) },
        RowLead.None,
        wraps = true,
        time = firstName(displayName(o.who)),
        menu = { close ->
            val mine = MenuEntry("I do it", "person") { taskWithUndo(c, o.what) }.takeUnless { c.hub.readOnly }
            MenuEntries(listOfNotNull(mine, MenuEntry("Copy", "copy") { copyText(o.what, "Text") }), close)
        }
    )
}

@Composable
private fun GivenRow(c: MeetingCtx, r: Row) {
    val copy = rememberCopyMessage(c)
    var copied by rememberSaveable(r.key) { mutableStateOf<String?>(null) }
    val told = when {
        r.status == "done" -> "Done"
        isUntold(r) -> "Not told yet"
        else -> null
    }
    ItemRow(
        taskTitle(r),
        { c.to.task(r) },
        RowLead.None,
        line = copied?.let { "Copied: $it" } ?: told,
        wraps = true,
        time = firstName(displayName(r.str("assignee").orEmpty())),
        menu = { close ->
            MenuItem("Copy a message about it", "copy", {
                close()
                copied = copy(r)
            })
            ActionMenu(r, c, close)
        }
    )
}

private fun LazyListScope.waysOn(c: MeetingCtx) {
    val recorded = c.m.str("transcript") != "notes"
    val ways = listOfNotNull(
        (AfterPart.Transcript to "comment").takeIf { recorded },
        AfterPart.Notes to "edit",
        AfterPart.FollowUp to "mail"
    )
    item(key = "ways") { GroupName(null, first = false) }
    items(ways, key = { "way-${it.first.code}" }) { (part, icon) ->
        ItemRow(part.label, { c.to.part(c.m, part) }, RowLead.Icon(icon))
    }
}

private fun LazyListScope.links(c: MeetingCtx) =
    itemsIndexed(docLinks(c.m), key = { i, _ -> "link-$i" }) { _, l ->
        val uri = LocalUriHandler.current
        ItemRow(l.title, { uri.openUri(l.url) }, RowLead.Icon("file"), line = l.domain)
    }

// Yes makes the summary again, as the hub then knows whose voice the room is.
internal fun answerRoom(c: MeetingCtx, me: Boolean) {
    val answer = mapOf("room_me" to if (me) 1 else 0)
    if (me) c.hub.after.look(c.m, Look.Recording, first = answer) else c.actions.change(c.m, answer, "Saved")
}

internal fun LazyListScope.notesSection(c: MeetingCtx, v: AfterView, focus: FocusRequester, headed: Boolean = true) {
    if (headed) item(key = "notes") { GroupName(AfterPart.Notes.label, first = true) }
    item(key = "notes-field") { NotesField(c.hub, c.m, v.notes, focus) }
    item(key = "note-actions") { if (!c.hub.readOnly) NoteActions(c, v.all) }
}
