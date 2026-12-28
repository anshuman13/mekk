package no.pradhan.agentview.nativeapp.codex.meetings

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalUriHandler
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.MenuItem
import io.github.anshuman13.tilework.Panel
import io.github.anshuman13.tilework.SwipeAction
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.color
import io.github.anshuman13.tilework.palette
import io.github.anshuman13.tilework.plural
import io.github.anshuman13.tilework.rememberCopyText
import io.github.anshuman13.tilework.stateLine
import kotlinx.coroutines.flow.mapNotNull
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.daysFrom
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.meetings.after.hasSummary
import no.pradhan.agentview.nativeapp.codex.meetings.after.toApprove
import no.pradhan.agentview.nativeapp.codex.needs.decisionsOf
import no.pradhan.agentview.nativeapp.codex.overview.actionsOf
import no.pradhan.agentview.nativeapp.codex.overview.allDay
import no.pradhan.agentview.nativeapp.sessions.waits
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RowLead
import androidx.compose.foundation.layout.Row as LineRow

// The rows of the Meetings pages.

// The meeting that is on or comes next. A tap opens it, Get ready asks Mordin to prepare you, Join opens its call on
// the day of the meeting.
@Composable
internal fun NextMeeting(m: Row, now: Long, wait: String?, onPrepare: () -> Unit, onOpen: () -> Unit) {
    val uri = LocalUriHandler.current
    val link = joinLink(m).takeIf { daysFrom(m.startsAt ?: now, now) <= 0 }
    Box(Modifier.padding(horizontal = Tokens.sp6, vertical = Tokens.sp2)) {
        Panel(Modifier.clip(RoundedCornerShape(Tokens.radiusLg)).clickable(onClick = onOpen)) {
            Column {
                Text(aheadLine(m, now), style = Type.subheadline, color = palette.fgMuted)
                Text(meetingTitle(m), style = Type.headline, color = palette.fgStrong)
                if (wait != null) Text(wait, style = Type.body, color = palette.fgMuted)
            }
            LineRow(horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)) {
                Button("Get ready", onPrepare, variant = ButtonVariant.Raised)
                if (link != null) Button("Join", { uri.openUri(link) }, variant = ButtonVariant.Filled)
            }
        }
    }
}

// A meeting with its people and its time. A long press has its notes and its calendar page.
@Composable
internal fun MeetingRow(m: Row, line: String?, onNotes: (Row) -> Unit, onOpen: () -> Unit) {
    ItemRow(
        meetingTitle(m),
        onOpen,
        RowLead.Icon("calendar"),
        line = line,
        time = if (allDay(m)) "All day" else m.startsAt?.let(::clock),
        menu = { close -> HeldMenu(m, onNotes, close) }
    )
}

@Composable
private fun HeldMenu(m: Row, onNotes: (Row) -> Unit, onClose: () -> Unit) {
    val uri = LocalUriHandler.current
    val calendar = if (m.id.startsWith("cal:")) safeHref(m.str("calendar_url")) else null
    MenuItem("Notes", "edit", {
        onClose()
        onNotes(m)
    })
    if (calendar != null) {
        MenuItem("Open calendar", "calendar", {
            onClose()
            uri.openUri(calendar)
        })
    }
}

// "Today 08:30", else its day.
internal fun heldTime(m: Row, now: Long): String? = m.startsAt?.let {
    if (daysFrom(it, now) == 0L) "Today ${clock(it)}" else shortDay(it, now)
}

// What came out of a meeting: "3 tasks to approve, 2 decisions", or that there is no summary.
internal fun heldLine(m: Row, items: List<Row>): String? {
    val waits = toApprove(actionsOf(items, m)).size
    val decided = decisionsOf(m).size
    val none = !hasSummary(m) && m.id.startsWith("cal:") && !isEvent(m)
    val parts = listOfNotNull(
        "${plural(waits, "task")} to approve".takeIf { waits > 0 },
        plural(decided, "decision").takeIf { decided > 0 },
        "No summary".takeIf { none }
    )
    return parts.joinToString(", ").ifEmpty { null }
}

// A meeting that was held, with what came out of it.
@Composable
internal fun HeldRow(m: Row, line: String?, p: FindPage) = ItemRow(
    meetingTitle(m),
    { p.links.meeting(m) },
    RowLead.Icon("calendar"),
    line = line,
    time = heldTime(m, p.now),
    menu = { close -> HeldMenu(m, p.links::notes, close) }
)

// A meeting that was found, with why under it and its day at the right.
@Composable
internal fun TwoLines(
    m: Row,
    title: String,
    line: CharSequence,
    now: Long,
    onNotes: (Row) -> Unit,
    onOpen: () -> Unit
) = ItemRow(
    title,
    onOpen,
    RowLead.Icon("calendar"),
    line = line,
    time = heldTime(m, now),
    menu = { close -> HeldMenu(m, onNotes, close) }
)

// The routine meetings of one day as one row that opens in place.
@Composable
internal fun RoutineRow(rows: List<Row>, row: @Composable (Row) -> Unit) {
    var open by rememberSaveable(rows[0].key) { mutableStateOf(false) }
    val titles = rows.map(::meetingTitle).distinct().joinToString(", ")
    Column {
        ItemRow(
            foldLabel(rows.size),
            { open = !open },
            RowLead.Icon(if (open) "chevron-down" else "chevron-right"),
            line = titles,
            time = rows.mapNotNull { it.startsAt }.minOrNull()?.let(::clock)
        )
        if (open) rows.forEach { row(it) }
    }
}

// A question a meeting left open. A tap opens the meeting, a swipe right resolves it.
@Composable
internal fun QuestionRow(
    q: Question,
    now: Long,
    onOpen: (Row) -> Unit,
    lead: RowLead = RowLead.Blank,
    onResolve: (Question) -> Unit
) {
    val resolve = SwipeAction("It is answered", "check") { onResolve(q) }
    ItemRow(
        q.text,
        { onOpen(q.meeting) },
        lead,
        line = "${meetingTitle(q.meeting)} · ${dayInLine(q.at, now)}",
        start = resolve,
        menu = { close ->
            MenuItem(resolve.label, resolve.icon.orEmpty(), {
                close()
                resolve.onSwipe()
            })
        }
    )
}

// What you wait for from one person. A tap opens the person, a swipe right copies a nudge.
@Composable
internal fun NudgeRow(g: Waiting, onPerson: (String) -> Unit) {
    val copyText = rememberCopyText()
    val uri = LocalUriHandler.current
    val nudge = SwipeAction("Copy a friendly reminder", "copy") { copyText(nudgeText(g), "Reminder") }
    val what = g.rows.joinToString(", ") { it.title }
    ItemRow(
        g.name,
        { onPerson(g.name) },
        RowLead.None,
        line = if (g.rows.any { it.late }) stateLine("Late", palette.err, what) else what,
        start = nudge,
        menu = { close ->
            MenuItem(nudge.label, nudge.icon.orEmpty(), {
                close()
                nudge.onSwipe()
            })
            g.rows.forEach { r ->
                val href = safeHref(r.url)
                if (href != null) {
                    MenuItem("Open ${r.title}", "link-external", {
                        close()
                        uri.openUri(href)
                    })
                }
            }
        }
    )
}
