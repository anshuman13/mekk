package no.pradhan.agentview.nativeapp.codex.today

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.RowTime
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.DAYS_PER_WEEK
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayIn
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.daysFrom
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.meetings.joinLink
import no.pradhan.agentview.nativeapp.codex.meetings.meetings
import no.pradhan.agentview.nativeapp.codex.overview.DayEntry
import no.pradhan.agentview.nativeapp.codex.overview.HomeDay
import no.pradhan.agentview.nativeapp.codex.overview.hasTime
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.codex.weekday
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RingState
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.doneSwipe
import no.pradhan.agentview.nativeapp.ui.openLink

private const val OVER = 0.5f

// How long before its start a meeting has Join, and how long after it.
private const val SOON_MS = 30 * MINUTE_MS
private const val LATE_JOIN_MS = 10 * MINUTE_MS

// What the rows of today do. unsaved are the tasks whose new time could not be saved.
internal class DayDoes(val links: TodayLinks, val tasks: TaskActions, val unsaved: Set<String>)

// The meetings by time, then the late tasks and those of today.
@Composable
internal fun DayRows(day: HomeDay, st: CodexState, now: Long, does: DayDoes) {
    val rows = remember(st.items, st.meetings) { (st.items + st.meetings).associateBy { it.table to it.key } }
    val (meetings, tasks) = (day.before + day.after).partition { it.meeting }
    meetings.forEach { e -> rows["meetings" to e.key]?.let { MeetingLine(e, it, now, does) } }
    (day.late + tasks + day.any).forEach { e -> rows["items" to e.key]?.let { TaskLine(e, it, now, does) } }
}

@Composable
private fun MeetingLine(e: DayEntry, m: Row, now: Long, does: DayDoes) {
    val browse = openLink()
    val link = joinLink(m)?.takeIf { !e.over && e.at - now in -LATE_JOIN_MS..SOON_MS }
    val join: (@Composable () -> Unit)? = link?.let { { Button("Join", { browse(it) }, size = ButtonSize.Sm) } }
    ItemRow(
        meetingTitle(m),
        { does.links.meeting(m) },
        RowLead.Icon("calendar"),
        if (e.over) Modifier.alpha(OVER) else Modifier,
        time = clock(e.at),
        trailing = join,
        low = true
    )
}

// "Friday", or "23 Dec" for one that was due longer ago.
private fun lateDay(at: Long, now: Long) = when {
    daysFrom(at, now) == -1L -> "Yesterday"
    daysFrom(at, now) > -DAYS_PER_WEEK -> weekday(at)
    else -> dayIn(at, now)
}

// A ring that ticks it off, and how late it is or its time.
@Composable
private fun TaskLine(e: DayEntry, r: Row, now: Long, does: DayDoes) {
    val end: @Composable (() -> Unit)? = when {
        e.key in does.unsaved -> ({ RowTime("Not saved", color = palette.err) })
        e.at < dayStart(now) -> ({ RowTime(lateDay(e.at, now), color = palette.err) })
        hasTime(e.at) -> ({ RowTime(clock(e.at)) })
        else -> null
    }
    val done = { does.tasks.done(r, "${taskTitle(r)} is done") }
    ItemRow(
        taskTitle(r),
        { does.links.row(r) },
        RowLead.Ring(RingState.Task),
        onRing = done,
        start = doneSwipe(done),
        trailing = end,
        low = true
    )
}
