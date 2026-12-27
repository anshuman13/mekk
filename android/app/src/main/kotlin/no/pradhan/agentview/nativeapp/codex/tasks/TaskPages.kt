package no.pradhan.agentview.nativeapp.codex.tasks

import no.pradhan.agentview.nativeapp.codex.DAYS_PER_WEEK
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.dayEnd
import no.pradhan.agentview.nativeapp.codex.dayIn
import no.pradhan.agentview.nativeapp.codex.dayPlus
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.isFinished
import no.pradhan.agentview.nativeapp.codex.overview.asked
import no.pradhan.agentview.nativeapp.codex.overview.dueAt
import no.pradhan.agentview.nativeapp.codex.overview.hasTime
import no.pradhan.agentview.nativeapp.codex.shownTitle
import no.pradhan.agentview.nativeapp.finance.Waiting

// What each page of Tasks shows, from the synced tasks: its groups and their order. What a row says is in TaskLine.kt.
// The desktop has the same in hub/tasks/pages.rs.

enum class TaskView(val route: String?, val title: String) {
    List(null, "Tasks"),
    Week("tasks:week", "The week"),
    Waiting("tasks:waiting", "Waiting on others"),
    Finished("tasks:finished", "Finished")
}

// What the end of a part's rows says: only a time where all are of one day, the day too, or since when somebody else
// has it. A late task says when it was due in any of them.
enum class End { Time, Day, Since }

data class TaskPart(val label: String, val rows: List<Row>, val end: End)

// more is the line under the last part that shows the next rows, blank a list without any task.
class TaskPageOf(val parts: List<TaskPart> = emptyList(), val more: String? = null, val blank: Boolean = false)

const val LATE = "Late"

private fun isOpen(r: Row) = r.status == "open" && r.source != "calendar"

fun dueOf(r: Row): Long? = r.at?.let(::dueAt)

// Tasks without a time: what people ask first, then as they were ranked, then the oldest edit.
val untimedOrder: Comparator<Row> =
    compareBy<Row>({ !asked(it) }, { it.rank ?: RANK_LAST }, { it.updatedAt }, { it.key })

private const val RANK_LAST = 1_000_000_000_000_000L

private class Dated(val row: Row, val at: Long)

// The open tasks with a date: the late ones by when they were due, then day by day, those with a time first.
private fun dated(rows: List<Row>, now: Long): List<Dated> {
    val start = dayStart(now)
    val timed = { t: Dated -> t.at < start || hasTime(t.at) }
    return rows.mapNotNull { r -> dueOf(r)?.let { Dated(r, it) } }.sortedWith(
        compareBy<Dated>(
            { if (it.at < start) 0L else dayStart(it.at) },
            { !timed(it) },
            { if (timed(it)) it.at else 0L }
        ).thenBy(untimedOrder) { it.row }
    )
}

// When a task was written: its first change. Unknown for one from before the source kept its time.
fun madeOf(r: Row): Long? =
    if ("source" in r.times) r.times.filterKeys { '@' !in it }.values.min() else null

private val WAITS = Regex("^waiting\\s+(?:on|for)\\s", RegexOption.IGNORE_CASE)

// Someone else does it.
fun waitsOnOther(r: Row) = !r.str("assignee").isNullOrBlank()

private fun waits(r: Row) = waitsOnOther(r) || (r.at == null && WAITS.containsMatchIn(shownTitle(r)))

fun waitsSince(r: Row): Long? = if (waitsOnOther(r)) r.times["assignee"] else madeOf(r)

// What a person asked for, or a source found and you have not confirmed.
fun fromPeople(r: Row) =
    (r.status == "suggested" && !waitsForAnswer(r)) ||
        (r.status == "open" && r.at == null && asked(r) && !waits(r))

private fun byWait(rows: List<Row>) =
    rows.filter(::waits).sortedWith(compareBy({ waitsSince(it) ?: Long.MAX_VALUE }, { it.key }))

// Late has those that kept sliding too, which wait for your answer.
private fun listParts(rows: List<Row>, slid: List<Row>, now: Long): List<TaskPart> {
    val mine = rows.filterNot(::waits)
    val all = dated(mine, now)
    val (start, end, week) = Triple(dayStart(now), dayEnd(now), dayPlus(now, DAYS_PER_WEEK.toLong()))
    fun between(from: Long, to: Long) = all.filter { it.at in from until to }.map { it.row }
    return listOf(
        TaskPart(LATE, between(Long.MIN_VALUE, start) + slid, End.Day),
        TaskPart("Today", between(start, end), End.Time),
        TaskPart("This week", between(end, week), End.Day),
        TaskPart("Later", between(week, Long.MAX_VALUE), End.Day),
        TaskPart(TaskView.Waiting.title, byWait(rows), End.Since),
        TaskPart("No date", mine.filter { it.at == null }.sortedWith(untimedOrder), End.Day)
    )
}

// The next seven days from today. What is late is on today.
private fun weekParts(rows: List<Row>, now: Long): List<TaskPart> {
    val all = dated(rows, now)
    return (0L until DAYS_PER_WEEK).map { i ->
        val (from, to) = dayPlus(now, i) to dayPlus(now, i + 1)
        val on = all.filter { it.at < to && (i == 0L || it.at >= from) }
        val day = dayIn(from, from, "EEEE d")
        TaskPart(if (i == 0L) "Today, $day" else day, on.map { it.row }, End.Time)
    }
}

private val WAITED = Regex("^waiting\\s+(?:on|for)\\s+([^:,]+)[:,]", RegexOption.IGNORE_CASE)

private fun waitedFor(r: Row) = r.str("assignee")?.trim()?.ifEmpty { null }
    ?: WAITED.find(shownTitle(r))?.groupValues?.get(1)?.trim() ?: "Others"

// Under who has it.
private fun waitingParts(rows: List<Row>) = byWait(rows).groupBy(::waitedFor)
    .map { (who, list) -> TaskPart(who, list, End.Since) }

// Those closed in the last month with any, and more months before.
private fun finishedPage(items: List<Row>, more: Int, now: Long): TaskPageOf {
    val done = items.filter(::isFinished).sortedWith(compareBy({ -it.statusTime }, { it.key }))
    val all = done.groupBy { dayIn(it.statusTime, now, "MMMM") }.map { (month, list) -> TaskPart(month, list, End.Day) }
    val next = all.getOrNull(more + 1)
    return TaskPageOf(all.take(more + 1), next?.let { "${it.label} and before" })
}

// How many tasks today has, with those that are late.
fun countToday(items: List<Row>, profile: String?, now: Long) =
    ours(items, profile).count { r -> isOpen(r) && dueOf(r)?.let { it < dayEnd(now) } == true }

private fun ours(items: List<Row>, profile: String?) = items.filter { !it.deleted && matchesProfile(profile, it) }

// profile is what the whole app shows; more is how often the last line of the page was tapped.
fun taskPage(items: List<Row>, profile: String?, view: TaskView, now: Long, more: Int = 0): TaskPageOf {
    val all = ours(items, profile)
    val rows = all.filter(::isOpen)
    val parts = when (view) {
        TaskView.List -> listParts(rows, oldTasks(all, null), now)
        TaskView.Week -> weekParts(rows, now)
        TaskView.Waiting -> waitingParts(rows)
        TaskView.Finished -> return finishedPage(all, more, now)
    }
    return TaskPageOf(parts.filter { it.rows.isNotEmpty() }, blank = all.none { isLive(it) || isFinished(it) })
}
