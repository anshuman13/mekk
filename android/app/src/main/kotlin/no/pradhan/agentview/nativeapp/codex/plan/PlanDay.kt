package no.pradhan.agentview.nativeapp.codex.plan

import io.github.anshuman13.tilework.plural
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.MORNING
import no.pradhan.agentview.nativeapp.codex.atHour
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.codexZone
import no.pradhan.agentview.nativeapp.codex.dayEnd
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.hourOf
import no.pradhan.agentview.nativeapp.codex.minuteOf
import no.pradhan.agentview.nativeapp.codex.tasks.estimateOf
import java.time.Instant
import java.time.LocalDate

// The rules of Plan my day: which task of today gets which time between the meetings, and what is too long. The desktop
// has the same in hub/home/plan.rs.

private const val HOUR_MIN = 60
private const val MIN_GAP = 15 * MINUTE_MS
private const val SLOT = 5 * MINUTE_MS

// What a set time takes when nobody said how long.
const val DEFAULT_MIN = 30
private const val START_HOUR = 8
private const val END_HOUR = 17

// The lengths to choose from.
val ASKED = listOf("~15m", "~30m", "~1h", "~2h").mapNotNull(::estimateOf)

// A free or busy time, from and to.
typealias Span = Pair<Long, Long>

// A task to plan: the time it has on that day already, and its length in minutes.
data class Job(val key: String, val at: Long?, val min: Int)

data class Slot(val key: String, val at: Long, val min: Int)

// long are those that find no room, with their length, and full why nothing fits at all.
data class Plan(val slots: List<Slot> = emptyList(), val long: List<Slot> = emptyList(), val full: String? = null)

private fun freeGaps(busy: List<Span>, window: Span): List<Span> {
    val out = ArrayList<Span>()
    var at = window.first
    for ((a, b) in busy.sortedBy { it.first }) {
        if (a > at) out.add(at to minOf(a, window.second))
        // A typed 09:00 is saved a second later.
        at = maxOf(at, b - b % MINUTE_MS)
        if (at >= window.second) break
    }
    out.add(at to window.second)
    return out.filter { it.second - it.first >= MIN_GAP }
}

private fun dateOf(t: Long): LocalDate = Instant.ofEpochMilli(t).atZone(codexZone).toLocalDate()

private fun working(day: Long): Span = dateOf(day).let { atHour(it, START_HOUR) to atHour(it, END_HOUR) }

// Where a task starts in a gap. One at 09:00 sharp would only have its day.
private fun startOf(gap: Span): Long {
    val at = Math.floorDiv(gap.first + SLOT - 1, SLOT) * SLOT
    return if (hourOf(at) == MORNING && minuteOf(at) == 0) at + SLOT else at
}

private fun holds(gap: Span, min: Int) = startOf(gap) + min * MINUTE_MS <= gap.second

// The start in the first gap that is long enough, which is shorter afterwards.
private fun take(gaps: MutableList<Span>, min: Int): Long? {
    val i = gaps.indexOfFirst { holds(it, min) }.takeIf { it >= 0 } ?: return null
    val at = startOf(gaps[i])
    gaps[i] = at + min * MINUTE_MS to gaps[i].second
    return at
}

private fun ends(at: Long, min: Int) = at + min * MINUTE_MS

// The tasks in their order around busy, without those in out. Who is taken out moves nobody else, but the time goes to
// one that was too long.
fun planOf(jobs: List<Job>, out: Set<String>, busy: List<Span>, day: Long, now: Long): Plan {
    val window = maxOf(now, working(day).first) to working(day).second
    val (fixed, open) = jobs.partition { it.at != null && ends(it.at, it.min) > now }
    val set = fixed.filter { it.key !in out }.map { Slot(it.key, it.at!!, it.min) }
    val gaps = { slots: List<Slot> -> freeGaps(busy + slots.map { it.at to ends(it.at, it.min) }, window) }
    val left = open.filter { it.key !in out }
    if (set.isEmpty() && left.isNotEmpty() && gaps(set).isEmpty()) {
        return Plan(full = fullWords(window.second - window.first < MIN_GAP, day, now))
    }
    val first = place(open, gaps(set)).filter { it.key !in out }
    val placed = first.mapTo(HashSet()) { it.key }
    val slots = set + first + place(left.filter { it.key !in placed }, gaps(set + first))
    val named = slots.mapTo(HashSet()) { it.key }
    return Plan(slots.sortedBy { it.at }, left.filter { it.key !in named }.map { Slot(it.key, 0L, it.min) })
}

private fun place(jobs: List<Job>, free: List<Span>): List<Slot> {
    val gaps = free.toMutableList()
    return jobs.mapNotNull { j -> take(gaps, j.min)?.let { Slot(j.key, it, j.min) } }
}

// "1 hour 30 min".
fun shortLength(min: Int): String {
    val hours = plural(min / HOUR_MIN, "hour").takeIf { min >= HOUR_MIN }
    val rest = "${min % HOUR_MIN} min".takeIf { min % HOUR_MIN > 0 || min == 0 }
    return listOfNotNull(hours, rest).joinToString(" ")
}

private fun fullWords(over: Boolean, day: Long, now: Long): String {
    val ends = clock(working(day).second)
    val which = if (day >= dayEnd(now)) "tomorrow" else "the day"
    return if (over) {
        "The working day ends at $ends, so nothing fits today any more."
    } else {
        "Your meetings fill $which until $ends. Nothing fits between them."
    }
}

enum class On(val title: String) {
    Today("Plan my day"),
    Tomorrow("Plan tomorrow");

    fun day(now: Long) = if (this == Today) dayStart(now) else dayEnd(now)

    // What was saved: moved are those that are not for today.
    fun done(n: Int, moved: Int): String = when {
        this == Tomorrow -> "${plural(n, "task")} ${isOr(n)} in tomorrow"
        n == 0 -> Tomorrow.done(moved, 0)
        else -> {
            val rest = if (moved == 0) "" else ", and $moved ${isOr(moved)} for tomorrow"
            "${plural(n, "task")} ${if (n == 1) "has" else "have"} a time now$rest"
        }
    }

    private fun isOr(n: Int) = if (n == 1) "is" else "are"
}

fun notSavedWords(names: List<String>) =
    "${names.singleOrNull() ?: "${names.size} tasks"} could not be saved."
