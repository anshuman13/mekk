package no.pradhan.agentview.nativeapp.codex.meetings.after

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.text.buildAnnotatedString
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonRow
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.Chevron
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MoreButton
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.flow.first
import no.pradhan.agentview.nativeapp.codex.HeldField
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.firstName
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingCtx
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingScroll
import no.pradhan.agentview.nativeapp.codex.meetings.NOTES_KEY
import no.pradhan.agentview.nativeapp.codex.meetings.NoteActions
import no.pradhan.agentview.nativeapp.codex.meetings.NotesField
import no.pradhan.agentview.nativeapp.codex.meetings.displayName
import no.pradhan.agentview.nativeapp.codex.meetings.docLinks
import no.pradhan.agentview.nativeapp.codex.meetings.peopleOf
import no.pradhan.agentview.nativeapp.codex.meetings.rememberNotes
import no.pradhan.agentview.nativeapp.codex.overview.actionsOf
import no.pradhan.agentview.nativeapp.codex.thread.decisionsOf
import no.pradhan.agentview.nativeapp.ui.itemGroup

// The page of a meeting that is over: the summary, what was decided, the tasks to approve and the words that lead to
// the rest. Without a summary it says why, over your notes.

private const val DECIDED_ROWS = 3
private const val DECIDED_KEY = "group-Decided"

// More names than this end in how many there are.
private const val NAMES = 3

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

// toNotes: the page was opened to write notes. decided is the decision it was opened at.
@Composable
internal fun AfterPage(c: MeetingCtx, toNotes: Boolean, decided: Int?) {
    val m = c.m
    val v = rememberAfter(c)
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val scroll = remember(list, scope) { MeetingScroll(list, FocusRequester(), scope) }
    var allDecided by rememberSaveable(m.key) { mutableStateOf(decided != null && decided >= DECIDED_ROWS) }
    var changing by rememberSaveable(m.key) { mutableStateOf<String?>(null) }
    var asking by rememberSaveable(m.key) { mutableStateOf(false) }
    LeadTo(m.key, scroll, toNotes, decided != null)
    Column(Modifier.fillMaxSize()) {
        PageHeader(meetingTitle(m), onBack = c.to.back) {
            MoreButton { close -> AfterMenu(c, v, { asking = true }, close) }
        }
        LazyColumn(Modifier.weight(1f).fillMaxWidth(), list, contentPadding = PaddingValues(bottom = Tokens.sp16)) {
            item(key = "head") { AfterLine(c) }
            whatIsKnown(c, v)
            decidedSection(m, decided, allDecided) { allDecided = true }
            if (v.look == null && !c.hub.readOnly && asksRoom(m, c.now)) item(key = "room") { RoomAsked(c) }
            approveSection(c, v.ticks) { changing = it.key }
            if (!hasSummary(m)) notesSection(c, v, scroll.notes)
            words(c, v)
        }
    }
    ChangeOf(c, v.ticks, changing) { changing = null }
    if (asking) AskSheet(c, v.all) { asking = false }
}

// Once, when the page was opened at one of its parts.
@Composable
private fun LeadTo(key: String, scroll: MeetingScroll, notes: Boolean, decided: Boolean) {
    var leads by rememberSaveable(key) { mutableStateOf(notes || decided) }
    LaunchedEffect(key) {
        if (!leads) return@LaunchedEffect
        leads = false
        snapshotFlow { scroll.list.layoutInfo.totalItemsCount }.first { it > 0 }
        if (notes) scroll.toNotes() else scroll.to(DECIDED_KEY)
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

// When it was and with whom. A name opens the person.
@Composable
private fun AfterLine(c: MeetingCtx) {
    val people = peopleOf(c.m)
    val shown = people.take(if (people.size > NAMES) NAMES - 1 else NAMES)
    val rest = people.drop(shown.size)
    var more by remember { mutableStateOf(false) }
    val names = shown.map { p -> firstName(displayName(p)) to { c.to.person(p) } } +
        listOf("${rest.size} more" to { more = true }).filter { rest.isNotEmpty() }
    val line = buildAnnotatedString {
        append(whenLine(c.m, c.now))
        if (names.isNotEmpty()) append(if (length == 0) "With " else ", with ")
        names.forEachIndexed { i, (name, press) ->
            append(if (i == 0) "" else if (i == names.lastIndex) " and " else ", ")
            append(name)
            addPress("name-$i", length - name.length until length, press)
        }
    }
    if (line.isEmpty()) return
    Box(Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp2)) {
        Text(line, style = Type.body, color = palette.fg)
        Menu(more, { more = false }) {
            rest.forEach { p ->
                MenuItem(displayName(p), "person", {
                    more = false
                    c.to.person(p)
                })
            }
        }
    }
}

@Composable
private fun NoSummary(c: MeetingCtx, v: AfterView) = Column {
    val says = missingSummary(c.m, v.look, v.nothing, v.notes.typed.isNotBlank())
    val pad = Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp2)
    if (says.failed) {
        Banner(says.line, pad, status = Status.Err)
    } else {
        Text(says.line, pad, style = Type.body, color = palette.fg)
    }
    if (c.hub.readOnly) return@Column
    ButtonRow(Modifier.padding(vertical = Tokens.sp4)) {
        says.presses.forEachIndexed { i, press ->
            val main = says.led && i == 0
            Button(
                press.label,
                { lookPress(c, v, press) },
                variant = if (main) ButtonVariant.Filled else ButtonVariant.Outlined
            )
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

private fun LazyListScope.decidedSection(m: Row, marked: Int?, open: Boolean, onOpen: () -> Unit) {
    val said = decisionsOf(m).withIndex().toList()
    itemGroup(
        "Decided",
        said,
        { "decided-${it.index}" },
        open,
        onOpen,
        limit = DECIDED_ROWS,
        more = { "Show all ${said.size}" },
        start = Tokens.listPad
    ) { (i, text) -> ListRow(text, selected = i == marked) }
}

@Composable
private fun RoomAsked(c: MeetingCtx) = Column {
    SectionHeader("Were you on the microphone in ${c.m.str("room")?.trim()}?")
    ButtonRow(Modifier.padding(vertical = Tokens.sp4)) {
        Button("No", { answerRoom(c, me = false) })
        Button("Yes", { answerRoom(c, me = true) })
    }
}

// Yes makes the summary again, as the hub then knows whose voice the room is.
internal fun answerRoom(c: MeetingCtx, me: Boolean) {
    val answer = mapOf("room_me" to if (me) 1 else 0)
    if (me) c.hub.after.look(c.m, Look.Recording, first = answer) else c.actions.change(c.m, answer, "Saved")
}

internal fun LazyListScope.notesSection(c: MeetingCtx, v: AfterView, focus: FocusRequester, headed: Boolean = true) {
    if (headed) item(key = NOTES_KEY) { SectionHeader(AfterPart.Notes.label) }
    item(key = "notes-field") {
        val emptyAtOpen = remember(c.m.key) { c.m.str("notes").isNullOrEmpty() }
        NotesField(c.hub, c.m, v.notes, emptyAtOpen, focus)
    }
    item(key = "note-actions") { if (!c.hub.readOnly) NoteActions(c, v.all) }
}

private fun LazyListScope.words(c: MeetingCtx, v: AfterView) {
    val words = afterWords(c.m, v.all, docLinks(c.m).size)
    words.forEach { part ->
        item(key = "word-${part.code}") {
            ListRow(part.label, trailing = { Chevron() }, onClick = { c.to.part(c.m, part) })
        }
    }
}
