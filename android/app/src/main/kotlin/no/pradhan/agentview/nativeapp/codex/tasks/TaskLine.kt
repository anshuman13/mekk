package no.pradhan.agentview.nativeapp.codex.tasks

import no.pradhan.agentview.nativeapp.codex.DAYS_PER_WEEK
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.board.CARD
import no.pradhan.agentview.nativeapp.codex.checkItems
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayIn
import no.pradhan.agentview.nativeapp.codex.daysFrom
import no.pradhan.agentview.nativeapp.codex.overview.askWho
import no.pradhan.agentview.nativeapp.codex.overview.asked
import no.pradhan.agentview.nativeapp.codex.overview.hasTime
import no.pradhan.agentview.nativeapp.codex.search.cardWord
import no.pradhan.agentview.nativeapp.codex.sheets.toConfirm
import no.pradhan.agentview.nativeapp.codex.shownTitle
import no.pradhan.agentview.nativeapp.ui.RingState

// What a task's row says: its title and the short text at its end.

// Open, or not confirmed yet: a task you can still act on.
fun isLive(row: Row) = row.status == "open" || row.status == "suggested"

fun isClosed(row: Row) = row.status == "done" || row.status == "dismissed"

fun taskTitle(row: Row) = withoutEstimate(shownTitle(row))

fun taskRing(row: Row) = when {
    isClosed(row) -> RingState.Done
    toConfirm(row) -> RingState.NeedsYou
    else -> RingState.Task
}

// Today, Tomorrow, the weekday, and from a week on the date.
fun dayName(at: Long, now: Long): String = when (daysFrom(at, now)) {
    0L -> "Today"
    1L -> "Tomorrow"
    in 2 until DAYS_PER_WEEK -> dayIn(at, at, "EEEE")
    else -> dayIn(at, now)
}

// Today, Yesterday, or the date.
private fun pastDay(at: Long, now: Long) = when (daysFrom(at, now)) {
    0L -> "Today"
    -1L -> "Yesterday"
    else -> dayIn(at, now)
}

// A task that is open or kept sliding, on a day that has passed.
fun taskLate(row: Row, now: Long) =
    (row.status == "open" || waitsForAnswer(row)) && row.at?.let { daysFrom(it, now) < 0 } == true

private fun dayAndTime(at: Long, now: Long): String {
    val name = dayName(at, now)
    val days = daysFrom(at, now)
    return when {
        !hasTime(at) || days >= DAYS_PER_WEEK -> name
        days == 0L -> clock(at)
        else -> "$name ${clock(at)}"
    }
}

fun taskEnd(row: Row, end: End, now: Long): String? = when {
    isClosed(row) -> pastDay(row.statusTime, now)
    row.status == "note" -> "Note"
    row.status == CARD -> cardWord(row)
    taskLate(row, now) -> dayIn(row.at ?: now, now)
    else -> whenOf(row, end, now) ?: about(row)
}

private fun whenOf(row: Row, end: End, now: Long): String? {
    val due = dueOf(row)
    return when (end) {
        End.Time -> due?.takeIf(::hasTime)?.let(::clock)
        End.Day -> due?.let { dayAndTime(it, now) }
        End.Since -> waitsSince(row)?.let { "Since ${dayIn(it, now)}" }
    }
}

// Who asked for it, how far its steps are, or that it repeats.
private fun about(row: Row): String? {
    val steps = checkItems(row.text)
    return when {
        asked(row) -> askWho(row)
        steps.isNotEmpty() -> "${steps.count { it.done }}/${steps.size}"
        isRepeat(row.text) -> "Repeats"
        else -> null
    }
}
