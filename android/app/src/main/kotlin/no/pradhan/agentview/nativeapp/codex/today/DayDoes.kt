package no.pradhan.agentview.nativeapp.codex.today

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import io.github.anshuman13.tilework.RowTime
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.codex.CodexState
import no.pradhan.agentview.nativeapp.codex.DAYS_PER_WEEK
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.TaskActions
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayIn
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.daysFrom
import no.pradhan.agentview.nativeapp.codex.overview.DayEntry
import no.pradhan.agentview.nativeapp.codex.overview.hasTime
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.codex.weekday
import no.pradhan.agentview.nativeapp.ui.ItemRow
import no.pradhan.agentview.nativeapp.ui.RingState
import no.pradhan.agentview.nativeapp.ui.RowLead
import no.pradhan.agentview.nativeapp.ui.doneSwipe

// What the rows of today do. unsaved are the tasks whose new time could not be saved.
internal class DayDoes(val links: TodayLinks, val tasks: TaskActions, val unsaved: Set<String>)

// The late tasks, then those of today by time.
@Composable
internal fun DayRows(tasks: List<DayEntry>, st: CodexState, now: Long, does: DayDoes) {
    val rows = remember(st.items) { st.items.associateBy { it.key } }
    tasks.forEach { e -> rows[e.key]?.let { TaskLine(e, it, now, does) } }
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
