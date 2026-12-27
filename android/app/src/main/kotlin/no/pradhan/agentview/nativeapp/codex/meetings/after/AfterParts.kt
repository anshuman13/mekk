package no.pradhan.agentview.nativeapp.codex.meetings.after

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.platform.LocalUriHandler
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.Chevron
import io.github.anshuman13.tilework.EmptyState
import io.github.anshuman13.tilework.ListRow
import io.github.anshuman13.tilework.PageHeader
import io.github.anshuman13.tilework.SectionHeader
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.meetings.ActionMenu
import no.pradhan.agentview.nativeapp.codex.meetings.ActionRow
import no.pradhan.agentview.nativeapp.codex.meetings.HeadLine
import no.pradhan.agentview.nativeapp.codex.meetings.MeetingCtx
import no.pradhan.agentview.nativeapp.codex.meetings.NewActionField
import no.pradhan.agentview.nativeapp.codex.meetings.displayName
import no.pradhan.agentview.nativeapp.codex.meetings.docLinks
import no.pradhan.agentview.nativeapp.codex.meetings.othersOf
import no.pradhan.agentview.nativeapp.codex.meetings.yourActions
import no.pradhan.agentview.nativeapp.codex.pinText
import no.pradhan.agentview.nativeapp.codex.pinsOf
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RowLead

// The pages behind the words of a meeting, each under its own name. said is what a search found in the transcript.
@Composable
internal fun MeetingPartPage(c: MeetingCtx, part: AfterPart, said: String?) {
    if (part == AfterPart.Agenda) return AgendaPart(c)
    val v = rememberAfter(c)
    when (part) {
        AfterPart.Tasks -> TasksPart(c, v)
        AfterPart.Transcript -> TranscriptPart(c, said)
        AfterPart.FollowUp -> FollowUpPart(c, v.all)
        AfterPart.Notes -> {
            val focus = remember { FocusRequester() }
            ListPart(c, part) { notesSection(c, v, focus, headed = false) }
        }
        AfterPart.Others -> ListPart(c, part) { othersParts(c, v.all) }
        AfterPart.Links -> ListPart(c, part) { linkParts(c, v.all) }
        AfterPart.Mine -> ListPart(c, part) { mineParts(c, v.all) }
        AfterPart.Agenda -> Unit
    }
}

// line is the muted one under the name. Without one it is the meeting's title, which opens it.
@Composable
internal fun PartPage(
    c: MeetingCtx,
    part: AfterPart,
    line: String? = null,
    actions: @Composable RowScope.() -> Unit = {},
    content: @Composable ColumnScope.() -> Unit
) = Column(Modifier.fillMaxSize()) {
    PageHeader(part.label, onBack = c.to.back, actions = actions)
    if (line != null) HeadLine(line) else HeadLine(meetingTitle(c.m), Modifier.clickable { c.to.meeting(c.m) })
    content()
}

@Composable
private fun ListPart(c: MeetingCtx, part: AfterPart, rows: LazyListScope.() -> Unit) = PartPage(c, part) {
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(vertical = Tokens.sp4), content = rows)
}

private fun LazyListScope.nothing() = item(key = "nothing") { EmptyState("Nothing here any more") }

// What you gave away, what they said they would do and what you said is not yours.
private fun LazyListScope.othersParts(c: MeetingCtx, all: List<Row>) {
    val given = all.filter(::isGiven)
    val said = othersOf(c.m)
    val dropped = all.filter { it.status == "dismissed" }
    if (given.isNotEmpty()) item(key = "given") { SectionHeader("Given by you") }
    items(given, key = { it.key }) { GivenRow(c, it) }
    if (said.isNotEmpty()) item(key = "said") { SectionHeader("They said they would") }
    itemsIndexed(said, key = { i, _ -> "said-$i" }) { _, o ->
        ListRow(o.what, displayName(o.who), onClick = { c.to.person(o.who) })
    }
    if (dropped.isNotEmpty()) item(key = "dropped") { SectionHeader("Not yours") }
    items(dropped, key = { it.key }) { r ->
        val back: (@Composable RowScope.() -> Unit)? = if (c.hub.readOnly) {
            null
        } else {
            { Button("Bring back", { c.actions.restore(r) }, size = ButtonSize.Sm) }
        }
        ListRow(taskTitle(r), trailing = back)
    }
    if (given.isEmpty() && said.isEmpty() && dropped.isEmpty()) nothing()
}

@Composable
private fun GivenRow(c: MeetingCtx, r: Row) {
    val copy = rememberCopyMessage(c)
    var copied by rememberSaveable(r.key) { mutableStateOf<String?>(null) }
    val untold = isUntold(r)
    val told = when {
        r.status == "done" -> ", done"
        untold -> ", not told yet"
        else -> ""
    }
    ItemRow(
        taskTitle(r),
        { c.to.task(r) },
        RowLead.None,
        line = copied?.let { "Copied: $it" } ?: (displayName(r.str("assignee").orEmpty()) + told),
        wraps = true,
        trailing = if (untold && !c.hub.readOnly) {
            { Button("Copy a message", { copied = copy(r) }, size = ButtonSize.Sm) }
        } else {
            null
        },
        menu = { close -> ActionMenu(r, c, close) }
    )
}

private fun LazyListScope.linkParts(c: MeetingCtx, all: List<Row>) {
    val pins = pinsOf(all, listOf(c.m))
    val links = docLinks(c.m)
    if (pins.isNotEmpty()) {
        item(key = "pinned") { SectionHeader("Pinned") }
        items(pins, key = { it.key }) { PinRow(c, it) }
    }
    if (links.isNotEmpty()) item(key = "links") { SectionHeader("Links") }
    itemsIndexed(links, key = { i, _ -> "link-$i" }) { _, l ->
        val uri = LocalUriHandler.current
        ListRow(l.title, l.domain, trailing = { Chevron() }, onClick = { uri.openUri(l.url) })
    }
    if (pins.isEmpty() && links.isEmpty()) nothing()
}

@Composable
private fun PinRow(c: MeetingCtx, r: Row) {
    val unpin: @Composable RowScope.() -> Unit = {
        Button("Unpin", { c.ops.pins.unpin(r) }, size = ButtonSize.Sm)
    }
    ListRow(pinText(r), trailing = unpin.takeUnless { c.hub.readOnly })
}

// The tasks that are yours, and the field that adds one.
private fun LazyListScope.mineParts(c: MeetingCtx, all: List<Row>) {
    items(yourActions(all).filter(::isMine), key = { it.key }) { ActionRow(it, c) }
    if (!c.hub.readOnly) item(key = "new-action") { NewActionField(c) }
}
