package no.pradhan.agentview.nativeapp.codex.meetings

import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.mapNotNull
import no.pradhan.agentview.nativeapp.codex.DAYS_PER_WEEK
import no.pradhan.agentview.nativeapp.codex.DAY_MS
import no.pradhan.agentview.nativeapp.codex.HOUR_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.codexZone
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.liveRows
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.needs.decisionsOf
import no.pradhan.agentview.nativeapp.codex.overview.allDay
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.sessions.since
import java.time.DayOfWeek
import java.time.Instant
import java.time.temporal.TemporalAdjusters

// The report of one week: what is still open, each task once with why it stands there, and what is done. What was
// decided comes from the decisions. The desktop has the same in hub/meetings/week.rs and load.rs.

private const val STUCK_ROLLS = 3L
private const val STUCK_DAYS = 30L

// Where they stand after what waits, what is late and what comes from a meeting.
private const val MOVED = 3
private const val OLD = 4

// task is null for sent mail without an answer, and nudge there for what waits on somebody.
class LeftOpen(
    val key: String,
    val title: String,
    val why: String,
    val late: Boolean = false,
    val task: Row? = null,
    val url: String? = null,
    val nudge: String? = null,
    val work: Boolean = true,
    internal val order: Pair<Int, Long> = 0 to 0L
)

class WeekReport(val start: Long, val end: Long, val done: List<Row>, val open: List<LeftOpen>)

fun mondayOf(now: Long, back: Long): Long = Instant.ofEpochMilli(now).atZone(codexZone).toLocalDate()
    .with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY)).minusWeeks(back)
    .atStartOfDay(codexZone).toInstant().toEpochMilli()

private fun madeAt(r: Row) = minOf(r.updatedAt, r.times.values.filter { it > 0 }.minOrNull() ?: r.updatedAt)

private fun days(n: Long) = if (n == 1L) "1 day" else "$n days"

private fun waitsOpen(name: String, w: WaitingRow, task: Row?, now: Long): LeftOpen {
    val who = name.substringBefore(" ")
    val since = if (w.days == 0) "" else " since ${shortDay(now - w.days * DAY_MS, now)}"
    return LeftOpen(
        w.key,
        w.title.replaceFirstChar { it.uppercase() },
        "You wait for $who$since",
        task = task,
        url = w.url,
        nudge = nudgeText(Waiting(name, listOf(w))),
        work = task == null || task.profile == "work",
        order = 0 to -w.days.toLong()
    )
}

private class WeekAsk(val start: Long, val end: Long, val now: Long, val back: Long, val held: Map<String, String>) {
    fun has(at: Long) = at in start until end

    // When it was due in this week and was not done.
    fun slipped(r: Row): Long? {
        val from = r.long("rolled_from")
        val due = (from ?: r.at)?.takeIf(::has) ?: return null
        return due.takeIf { from != null || due < dayStart(now) }
    }

    fun ofWeek(r: Row): LeftOpen? {
        val due = slipped(r)
        val meeting = held["${r.profile}:${r.meetingId}"]
        return when {
            due != null -> row(r, "Late since ${dayInLine(due, now)}", 1 to due, late = true)
            meeting != null -> row(r, "From $meeting", 2 to 0L)
            else -> null
        }
    }

    fun stuck(r: Row): LeftOpen? {
        val rolls = r.long("rolls") ?: 0L
        val age = (now - madeAt(r)) / DAY_MS
        return when {
            back > 0 -> null
            rolls >= STUCK_ROLLS -> row(r, "Moved $rolls times", MOVED to -rolls)
            age > STUCK_DAYS -> row(r, "Open for ${days(age)}", OLD to -age)
            else -> null
        }
    }

    private fun row(r: Row, why: String, order: Pair<Int, Long>, late: Boolean = false) =
        LeftOpen(r.key, taskTitle(r), why, late, r, work = r.profile == "work", order = order)
}

// The week that began so many weeks ago. What is stuck or waits on someone is of today, so only this week has it.
fun weekReport(
    meetings: List<Row>,
    items: List<Row>,
    briefs: List<Row>,
    profile: String?,
    now: Long,
    back: Long
): WeekReport {
    val (start, end) = mondayOf(now, back) to mondayOf(now, back - 1)
    val held = liveRows(meetings).filter { m -> m.startsAt?.let { it in start until end && it <= now } == true }
    val ask = WeekAsk(start, end, now, back, held.associate { it.key to meetingTitle(it) })
    val live = items.filter { !it.deleted }
    val done = live.filter { it.status == "done" && ask.has(it.statusTime) }.sortedByDescending { it.statusTime }
    val waits = waitingByPerson(items, briefs, profile, now).flatMap { g -> g.rows.map { g.name to it } }
    val asked = waits.associateBy { it.second.key }
    val tasks = live.filter { it.status == "open" && it.source != "calendar" }
    val mail = waits.filter { (_, w) -> back == 0L && tasks.none { it.key == w.key } }
        .map { (name, w) -> waitsOpen(name, w, null, now) }
    val open = tasks.mapNotNull { r ->
        val own = ask.ofWeek(r)
        val wait = asked[r.key]?.takeIf { own != null || back == 0L }
        wait?.let { (name, w) -> waitsOpen(name, w, r, now) } ?: own ?: ask.stuck(r)
    }
    val byWhy = compareBy<LeftOpen>({ it.order.first }, { it.order.second }, { it.title })
    return WeekReport(start, end, done, (mail + open).sortedWith(byWhy))
}

// "21 to 27 December", or "28 December to 3 January".
fun weekDates(w: WeekReport, now: Long): String {
    val last = w.end - 1
    val month = { at: Long -> Instant.ofEpochMilli(at).atZone(codexZone).month }
    val from = if (month(w.start) == month(last)) {
        Instant.ofEpochMilli(w.start).atZone(codexZone).dayOfMonth.toString()
    } else {
        longDay(w.start, now)
    }
    return "$from to ${longDay(last, now)}"
}

// The report as text, with only what is of work.
fun weekText(w: WeekReport, decided: List<LoggedDecision>, now: Long): String {
    val said = decided.filter { it.meeting.profile == "work" }.groupBy { meetingTitle(it.meeting) }
    fun part(label: String, rows: List<String>) =
        if (rows.isEmpty()) null else "## $label\n\n${rows.joinToString("\n") { "- $it" }}"
    val parts = listOfNotNull(
        "# Week of ${shortDay(w.start, now)}",
        part("Done", w.done.filter { it.profile == "work" }.map(::taskTitle)),
        part("Decided", said.flatMap { (title, rows) -> rows.map { "${it.text} ($title)" } }),
        part("Still open", w.open.filter { it.work }.map { "${it.title} (${it.why})" })
    )
    return parts.joinToString("\n\n") + "\n"
}

private const val WEEKS = 8L
private const val LIST_WEEKS = 4L
private const val DAYS_PER_WEEK = 7L
private const val MAX_HOURS = 8L

class WeekHours(val start: Long, val hours: Double)

class SeriesHours(val latest: Row, val times: Int, val hours: Double, val decisions: Int) {
    val line: String
        get() {
            val often = if (times == 1) "Once" else "$times times"
            val made = when (decisions) {
                0 -> "nothing decided"
                1 -> "1 decision"
                else -> "$decisions decisions"
            }
            return "$often, $made"
        }
}

class MeetingHours(val weeks: List<WeekHours>, val series: List<SeriesHours>)

private const val NO_HOURS = 0.05
private const val WHOLE_HOURS = 9.95

fun hoursText(h: Double): String = when {
    h < NO_HOURS -> "0 h"
    h < WHOLE_HOURS -> String.format(java.util.Locale.ENGLISH, "%.1f h", h)
    else -> String.format(java.util.Locale.ENGLISH, "%.0f h", h)
}

private fun hoursOf(m: Row): Double {
    val from = m.startsAt
    val to = m.endsAt
    val long = if (from == null || to == null || allDay(m)) 0L else maxOf(0L, to - from)
    return minOf(long, MAX_HOURS * HOUR_MS).toDouble() / HOUR_MS
}

// The hours of the last eight weeks, oldest first, and the meetings that repeat with the most time of the last four.
fun meetingHours(meetings: List<Row>, now: Long): MeetingHours {
    val timed = liveRows(meetings).filter { hoursOf(it) > 0.0 && !isEvent(it) }
    val weeks = (WEEKS - 1 downTo 0L).map { back ->
        val span = mondayOf(now, back) until mondayOf(now, back - 1)
        WeekHours(span.first, timed.filter { it.startsAt!! in span }.sumOf(::hoursOf))
    }
    val span = LIST_WEEKS * DAYS_PER_WEEK * DAY_MS
    val series = timed.filter { it.startsAt!! in (now - 2 * span)..now && seriesTitle(it.title).isNotEmpty() }
        .groupBy(::seriesKeyOf).values.filter { it.size > 1 }.mapNotNull { all ->
            val recent = all.filter { it.startsAt!! >= now - span }
            if (recent.isEmpty()) return@mapNotNull null
            val decided = recent.sumOf { decisionsOf(it).size }
            SeriesHours(all.maxBy { it.startsAt!! }, recent.size, recent.sumOf(::hoursOf), decided)
        }
    return MeetingHours(weeks, series.sortedWith(compareBy({ -it.hours }, { meetingTitle(it.latest) })))
}
