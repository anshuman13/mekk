package no.pradhan.agentview.nativeapp.codex.overview

import io.github.anshuman13.tilework.plural
import no.pradhan.agentview.nativeapp.codex.MORNING
import no.pradhan.agentview.nativeapp.codex.NOON
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.atHour
import no.pradhan.agentview.nativeapp.codex.codexZone
import no.pradhan.agentview.nativeapp.codex.dayEnd
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.daysFrom
import no.pradhan.agentview.nativeapp.codex.hourOf
import no.pradhan.agentview.nativeapp.codex.minuteOf
import no.pradhan.agentview.nativeapp.codex.tasks.matchesProfile
import no.pradhan.agentview.nativeapp.codex.tasks.untimedOrder
import java.time.Instant

// The rows of today, from the synced tasks and meetings. The desktop has the same in hub/home/day.rs.

// over is a meeting that has ended.
data class DayEntry(val key: String, val at: Long, val meeting: Boolean, val over: Boolean = false)

data class HomeDay(
    val late: List<DayEntry>,
    val before: List<DayEntry>,
    val after: List<DayEntry>,
    // Due today at no time.
    val any: List<DayEntry>
) {
    val empty get() = late.isEmpty() && before.isEmpty() && after.isEmpty() && any.isEmpty()
}

// A task at 00:00 has only its day, which these rules know as 09:00.
fun dueAt(at: Long) = if (hourOf(at) == 0 && minuteOf(at) == 0) atMorning(at) else at

private fun atMorning(at: Long) = atHour(Instant.ofEpochMilli(at).atZone(codexZone).toLocalDate(), MORNING)

// tasks are the open ones with when they are due, meetings have a start and an end.
fun homeDay(tasks: List<Pair<String, Long>>, meetings: List<Triple<String, Long, Long>>, now: Long): HomeDay {
    val start = dayStart(now)
    val noon = atHour(Instant.ofEpochMilli(now).atZone(codexZone).toLocalDate(), NOON)
    val all = tasks.map { (key, at) -> DayEntry(key, dueAt(at), meeting = false) } +
        meetings.filter { it.second >= start }.map { (key, at, ends) -> DayEntry(key, at, true, ends <= now) }
    // A meeting before the task at the same time.
    val parts = all.filter { it.at < dayEnd(now) }.sortedWith(compareBy({ it.at }, { !it.meeting })).groupBy {
        when {
            it.at < start -> 0
            !it.meeting && !hasTime(it.at) -> ANY_PART
            it.at < noon -> 1
            else -> 2
        }
    }
    fun part(n: Int) = parts[n].orEmpty()
    return HomeDay(part(0), part(1), part(2), part(ANY_PART))
}

private const val ANY_PART = 3

// "2 days", for a task that was due before today.
fun lateFor(at: Long, now: Long) = plural(-daysFrom(at, now).toInt(), "day")

fun homeDayOf(items: List<Row>, meetings: List<Row>, profile: String?, now: Long): HomeDay {
    val open = items.filter {
        !it.deleted && it.status == "open" && it.source != "calendar" && matchesProfile(profile, it)
    }
    val tasks = open.sortedWith(untimedOrder).mapNotNull { r -> r.at?.let { r.key to it } }
    val met = dayMeetings(meetings, profile).filterNot(::allDay).map { m ->
        val starts = m.startsAt ?: 0L
        Triple(m.key, starts, m.endsAt ?: starts)
    }
    return homeDay(tasks, met, now)
}
