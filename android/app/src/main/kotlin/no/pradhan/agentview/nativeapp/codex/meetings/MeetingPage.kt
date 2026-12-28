package no.pradhan.agentview.nativeapp.codex.meetings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalUriHandler
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.ConfirmDialog
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.FormSheet
import io.github.anshuman13.tilework.Menu
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.MenuSeparator
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.PropChip
import io.github.anshuman13.tilework.PropPanel
import io.github.anshuman13.tilework.TextField
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.plural
import io.github.anshuman13.tilework.rememberCopyText
import kotlinx.coroutines.flow.update
import no.pradhan.agentview.nativeapp.app.hub.askCodex
import no.pradhan.agentview.nativeapp.app.text
import no.pradhan.agentview.nativeapp.chat.chats.line
import no.pradhan.agentview.nativeapp.chat.composer.says
import no.pradhan.agentview.nativeapp.codex.ChangedElsewhere
import no.pradhan.agentview.nativeapp.codex.HeldField
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.askIn
import no.pradhan.agentview.nativeapp.codex.board.TitleField
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.needs.decisionsOf
import no.pradhan.agentview.nativeapp.codex.overview.actionsOf
import no.pradhan.agentview.nativeapp.codex.overview.allDay
import no.pradhan.agentview.nativeapp.codex.prepText
import no.pradhan.agentview.nativeapp.codex.rememberHeld
import no.pradhan.agentview.nativeapp.codex.sheets.InPage
import no.pradhan.agentview.nativeapp.travel.Notes
import no.pradhan.agentview.nativeapp.ui.FootButton
import no.pradhan.agentview.nativeapp.ui.FootButtons
import no.pradhan.agentview.nativeapp.ui.GroupName
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.LargeTitle
import no.pradhan.agentview.nativeapp.ui.RoundMore
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.WhereHeader

// A meeting before it and while it runs: its facts as chips, what to talk about with ticks, your notes and what was
// decided last time. Join turns it to On now, and It is over leads to what came out of it (after/AfterPage.kt).

@Composable
private fun rememberPrep(c: MeetingCtx): MeetingPrep {
    val resolved by c.hub.resolvedQuestions.collectAsStateWithLifecycle()
    val st = c.st
    return remember(st.meetings, st.items, c.m.key, c.now / MINUTE_MS, resolved) {
        val points = if (isSolo(c.m)) emptyList() else pointsFor(c.m, st.items, st.meetings)
        val prior = if (isSolo(c.m)) emptyList() else priorWith(c.m, st.meetings, st.items)
        val open = visibleQuestions(openQuestions(st.meetings, c.now), resolved)
        MeetingPrep(points, prior, open.filter { q -> prior.any { it.meeting.key == q.meeting.key } })
    }
}

private fun onNow(m: Row, now: Long) = meetingState(m, now) == MState.Live && !isEvent(m)

// toNotes: it was opened to write notes. onOver leads to the page of what came out of it.
@Composable
internal fun MeetingPage(c: MeetingCtx, toNotes: Boolean, onOver: () -> Unit) {
    val m = c.m
    val prep = rememberPrep(c)
    val notes = rememberNotes(c.hub, m)
    val focus = remember(m.key) { FocusRequester() }
    var joined by rememberSaveable(m.key) { mutableStateOf(false) }
    var adding by rememberSaveable(m.key) { mutableStateOf(false) }
    val runs = joined || onNow(m, c.now)
    val found = remember(prep, c.now / MINUTE_MS) { talkFound(prep, c.now) }
    val points = remember(found, m) { talkPoints(found, m.str("agenda").orEmpty()) }
    LaunchedEffect(m.key) { if (toNotes) focus.requestFocus() }
    Column(Modifier.fillMaxSize()) {
        WhereHeader("calendar", "Meetings", c.to.back, {
            RoundMore { close -> BeforeMenu(c, points, notes, { adding = true }, close) }
        })
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).imePadding().padding(bottom = Tokens.sp16)) {
            LargeTitle(meetingTitle(m))
            BeforeChips(c, runs)
            val room = if (runs) m.str("room")?.ifBlank { null } else null
            if (room != null && m.long("room_me") == null && !c.hub.readOnly) RoomQuestion(c)
            Talk(c, points)
            Notes(c, notes, focus)
            YourTasks(c, adding) { adding = false }
            LastTime(c, prep.prior.firstOrNull())
        }
        FootButtons(c.hub.shell.snackFloor) {
            BeforeButtons(c, runs, { joined = true }) {
                notes.save()
                onOver()
            }
        }
    }
}

@Composable
private fun BeforeButtons(c: MeetingCtx, runs: Boolean, onJoin: () -> Unit, onOver: () -> Unit) {
    val uri = LocalUriHandler.current
    val link = joinLink(c.m)
    if (runs) {
        if (link != null) FootButton("Open the call", { uri.openUri(link) })
        FootButton("It is over", onOver, filled = true)
        return
    }
    if (!c.hub.readOnly) {
        FootButton("Get me ready", { c.hub.askCodex(askIn(c.st, prepText(c.m, c.now), c.m.profile), c.m.profile) })
    }
    if (link != null) {
        FootButton("Join", {
            onJoin()
            uri.openUri(link)
        }, filled = true)
    }
}

private const val MINUTES_PER_HOUR = 60L

private fun lengthOf(m: Row): String? {
    val from = m.startsAt
    val to = m.endsAt
    val min = if (from == null || to == null || allDay(m)) 0L else (to - from) / MINUTE_MS
    return when {
        min <= 0 -> null
        min < MINUTES_PER_HOUR -> "$min min"
        min % MINUTES_PER_HOUR == 0L -> "${min / MINUTES_PER_HOUR} h"
        else -> "${min / MINUTES_PER_HOUR} h ${min % MINUTES_PER_HOUR} min"
    }
}

@Composable
private fun BeforeChips(c: MeetingCtx, runs: Boolean) {
    val m = c.m
    val at = when {
        runs -> "On now" + m.endsAt?.let { ", until ${clock(it)}" }.orEmpty()
        else -> aheadTime(m, c.now)
    }
    FactChips(c, at, m.str("room")?.ifBlank { null })
}

// When it is, how long, where, with whom and how often it comes back.
@Composable
internal fun FactChips(c: MeetingCtx, at: String, room: String?) {
    val m = c.m
    val uri = LocalUriHandler.current
    val calendar = safeHref(m.str("calendar_url"))
    val length = lengthOf(m)
    val people = peopleOf(m)
    val often = remember(c.st.meetings, m.key) {
        val family = listOf(m) + seriesOf(c.st.meetings, m)
        if (m.key in inSeries(c.st.meetings)) oftenOf(family, m).ifEmpty { "Its meetings" } else null
    }
    PropPanel(Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp4)) {
        val open = calendar?.let { { uri.openUri(it) } }
        if (at.isNotEmpty()) PropChip(at, icon = "calendar", onClick = open)
        if (length != null) PropChip(length, icon = "clock", onClick = open)
        if (room != null) PropChip(room, icon = "home", onClick = open)
        if (people.isNotEmpty()) PeopleChip(c, people)
        if (often != null) PropChip(often, icon = "sync", onClick = { c.to.series(seriesKeyOf(m)) })
    }
}

// Each person with how much waits between you, and the way to their page.
@Composable
private fun PeopleChip(c: MeetingCtx, people: List<String>) = Box {
    var open by remember { mutableStateOf(false) }
    PropChip(plural(people.size, "person", "people"), icon = "person", onClick = { open = true })
    Menu(open, { open = false }) {
        val waits = remember(c.st, c.m.key) { waitsOf(c.m, c.st.meetings, c.st.items, c.st.briefs, c.now) }
        people.forEach { p ->
            val mine = waits.fromYou.count { it.person?.let { who -> sameName(who, p) } == true }
            val theirs = waits.fromThem.count { it.person?.let { who -> sameName(who, p) } == true }
            val says = listOfNotNull(
                "$mine for you".takeIf { mine > 0 },
                "$theirs from them".takeIf { theirs > 0 }
            ).joinToString(", ")
            MenuItem(displayName(p) + if (says.isEmpty()) "" else ": $says", "person", {
                open = false
                c.to.person(p)
            })
        }
    }
}

private fun agendaOf(c: MeetingCtx) = c.hub.codex.current(c.m).str("agenda").orEmpty()

private fun writeAgenda(c: MeetingCtx, agenda: String) =
    c.hub.codex.update(c.hub.codex.current(c.m), mapOf("agenda" to agenda))

@Composable
private fun Talk(c: MeetingCtx, points: List<TalkPoint>) {
    var adding by rememberSaveable(c.m.key) { mutableStateOf(false) }
    val act = !c.hub.readOnly
    GroupName("Talk about", first = true)
    points.forEach { p ->
        val tick = { if (act) writeAgenda(c, tickTalk(agendaOf(c), p.text, !p.done)) }
        ItemRow(
            p.text,
            { tick() },
            RowLead.Tick(p.done),
            line = p.meta.ifEmpty { null },
            wraps = true,
            menu = { close -> PointMenu(c, p, close) }
        )
    }
    if (act) AddRow("Add a point") { adding = true }
    if (adding) {
        OneLineSheet("Add a point", "What do you want to talk about?", { adding = false }) { typed ->
            addTalk(agendaOf(c), typed)?.let { writeAgenda(c, it) }
        }
    }
}

@Composable
internal fun AddRow(label: String, onAdd: () -> Unit) = ItemRow(label, onAdd, RowLead.Icon("add"), low = true)

@Composable
private fun PointMenu(c: MeetingCtx, p: TalkPoint, close: () -> Unit) {
    val copyText = rememberCopyText()
    if (!c.hub.readOnly) {
        MenuItem("Make a task", "add", {
            close()
            taskWithUndo(c, p.text)
        })
    }
    MenuItem("Copy", "copy", {
        close()
        copyText(p.text, "Point")
    })
    if (p.own && !c.hub.readOnly) {
        MenuItem("Take it away", "close", {
            close()
            writeAgenda(c, removeTalk(agendaOf(c), p.text))
        })
    }
}

internal fun taskWithUndo(c: MeetingCtx, text: String) {
    makeAction(c, text)?.let { r ->
        c.actions.undoable("Task made") { c.actions.edit(r, mapOf("deleted" to true)) }
    }
}

// One line of text in a sheet.
@Composable
internal fun OneLineSheet(title: String, hint: String, onDismiss: () -> Unit, onText: (String) -> Unit) {
    var typed by rememberSaveable { mutableStateOf("") }
    val text = typed.trim()
    FormSheet(title, "Add", text.isNotEmpty(), text.isNotEmpty(), {
        onText(text)
        onDismiss()
    }, onDismiss) {
        val focus = remember { FocusRequester() }
        LaunchedEffect(focus) { focus.requestFocus() }
        TextField(
            typed,
            { typed = it },
            Modifier.padding(horizontal = Tokens.listPad).focusRequester(focus),
            placeholder = hint
        )
    }
}

@Composable
private fun Notes(c: MeetingCtx, notes: HeldField, focus: FocusRequester) {
    GroupName("Notes", first = true)
    NotesField(c.hub, c.m, notes, focus)
    if (!c.hub.readOnly) NoteActions(c, remember(c.st.items, c.m.key) { actionsOf(c.st.items, c.m) })
}

// The tasks of the meeting that are yours, and the field that adds one.
@Composable
private fun YourTasks(c: MeetingCtx, adding: Boolean, onDone: () -> Unit) {
    val rows = remember(c.st.items, c.m.key) { yourActions(actionsOf(c.st.items, c.m)) }
    if (rows.isNotEmpty()) GroupName("Your tasks", first = true)
    rows.forEach { ActionRow(it, c) }
    if (adding) OneLineSheet("Add a task", "Send the slides friday", onDone) { makeAction(c, it) }
}

@Composable
private fun LastTime(c: MeetingCtx, last: Prior?) {
    val said = last?.let { decisionsOf(it.meeting) }.orEmpty()
    if (last == null || said.isEmpty()) return
    GroupName("Last time, ${last.meeting.startsAt?.let { longDay(it, c.now) }.orEmpty()}", first = true)
    said.forEach { ItemRow(it, { c.to.meeting(last.meeting) }, RowLead.Icon("check"), wraps = true) }
}

@Composable
private fun BeforeMenu(
    c: MeetingCtx,
    points: List<TalkPoint>,
    notes: HeldField,
    onTask: () -> Unit,
    close: () -> Unit
) {
    val uri = LocalUriHandler.current
    val copyText = rememberCopyText()
    val go = { run: () -> Unit -> { close().also { run() } } }
    MenuItem("Copy what to talk about", "copy", go { copyText(talkList(meetingTitle(c.m), points), "List") })
    safeHref(c.m.str("calendar_url"))?.let { MenuItem("Open the calendar", "calendar", go { uri.openUri(it) }) }
    MenuItem("Copy as text", "copy", go { copyText(meetingMarkdown(c.m, actionsOf(c.st.items, c.m)), "Meeting") })
    if (c.hub.readOnly) return
    MenuItem("Add a task", "add", go(onTask))
    if (notes.typed.isNotEmpty()) {
        MenuSeparator()
        MenuItem("Delete my notes", "trash", go { deleteNotes(c, notes) }, danger = true)
    }
}

// They come back with Undo.
internal fun deleteNotes(c: MeetingCtx, notes: HeldField) {
    notes.save()
    c.actions.change(c.hub.codex.current(c.m), mapOf("notes" to ""), "Notes deleted")
    notes.rewritten { "" }
}

// Notes for a meeting that is in no calendar. A page that was left without a word goes again.
@Composable
internal fun NotesPage(c: MeetingCtx) {
    val m = c.m
    val notes = rememberNotes(c.hub, m)
    val title = rememberHeld(c.hub, m, "title")
    SaveSoon(title)
    val focus = remember(m.key) { FocusRequester() }
    var person by rememberSaveable(m.key) { mutableStateOf(false) }
    var adding by rememberSaveable(m.key) { mutableStateOf(false) }
    var asks by rememberSaveable(m.key) { mutableStateOf(false) }
    val now by rememberUpdatedState(c)
    DisposableEffect(m.key) {
        onDispose {
            val row = now.hub.codex.current(m)
            val words = listOf(title.typed, notes.typed, row.str("notes").orEmpty())
            val empty = words.all { it.isBlank() } && actionsOf(now.st.items, m).isEmpty() && peopleOf(row).isEmpty()
            if (empty && !now.hub.readOnly) now.hub.codex.update(row, mapOf("deleted" to true))
        }
    }
    Column(Modifier.fillMaxSize()) {
        WhereHeader("calendar", "Meetings", c.to.back, {
            RoundMore { close ->
                MenuItem("Add a task", "add", { close().also { adding = true } })
                MenuItem("Delete my notes", "trash", { close().also { asks = true } }, danger = true)
            }
        })
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).imePadding().padding(bottom = Tokens.sp16)) {
            NameField(title, c.hub.readOnly)
            NotesChips(c) { person = true }
            Notes(c, notes, focus)
            YourTasks(c, adding) { adding = false }
        }
        FootButtons(c.hub.shell.snackFloor) { FootButton("Done", c.to.back, filled = true) }
    }
    if (person) {
        OneLineSheet("Add a person", "Name", { person = false }) { name ->
            val row = c.hub.codex.current(m)
            c.hub.codex.update(row, mapOf("people" to encodeResolved((peopleOf(row) + name).distinct())))
        }
    }
    if (asks) {
        ConfirmDialog("Delete your notes?", "", "Delete", {
            notes.save()
            title.save()
            c.actions.change(c.hub.codex.current(m), mapOf("deleted" to true), "Notes deleted")
            c.to.back()
        }, onDismiss = { asks = false })
    }
}

@Composable
private fun NameField(title: HeldField, readOnly: Boolean) = Column(InPage) {
    val keys = LocalFocusManager.current
    val focus = remember { FocusRequester() }
    TitleField(title.typed, title::type, readOnly, { keys.clearFocus() }, focus, hint = "Name of the meeting")
    ChangedElsewhere(title)
}

@Composable
private fun NotesChips(c: MeetingCtx, onPerson: () -> Unit) {
    PropPanel(Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp4)) {
        PropChip(heldTime(c.m, c.now).orEmpty(), icon = "calendar")
        val people = peopleOf(c.m)
        if (people.isNotEmpty()) PeopleChip(c, people)
        if (!c.hub.readOnly) PropChip("Add a person", icon = "add", set = false, onClick = onPerson)
    }
}

// The route of a meeting that was deleted on another device.
@Composable
internal fun GoneMeeting(onBack: () -> Unit) = Column(Modifier.fillMaxSize()) {
    PageHeader("Meeting", onBack = onBack)
    EmptyState("This meeting is gone", small = false)
}
