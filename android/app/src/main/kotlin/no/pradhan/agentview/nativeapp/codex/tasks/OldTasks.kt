package no.pradhan.agentview.nativeapp.codex.tasks

import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.dayIn
import no.pradhan.agentview.nativeapp.codex.daysFrom
import no.pradhan.agentview.nativeapp.codex.isSlid
import no.pradhan.agentview.nativeapp.codex.same.countWord

// The tasks that kept sliding from day to day and wait for your answer: which they are and what each answer does. The
// desktop has the same in old.rs.

// Within a year of it a date needs no year.
private const val NO_YEAR_DAYS = 300L

fun waitsForAnswer(r: Row) = !r.deleted && r.status == "suggested" && isSlid(r)

// The first day it was due.
fun slidSince(r: Row): Long = firstDue(r) ?: r.long("rolled_from") ?: r.at ?: 0L

// Those that wait, the oldest first.
fun oldTasks(items: List<Row>, profile: String?): List<Row> =
    items.filter { waitsForAnswer(it) && matchesProfile(profile, it) }
        .sortedWith(compareBy<Row> { slidSince(it) }.thenBy { it.key })

private fun dated(at: Long, now: Long, form: String) =
    dayIn(at, if (daysFrom(now, at) < NO_YEAR_DAYS) at else now, form)

fun oldDate(at: Long, now: Long) = dated(at, now, "d MMMM")

// What an answer does. shift is the day of Another day.
sealed interface OldAnswer {
    data object Drop : OldAnswer
    data object Today : OldAnswer
    data class Another(val shift: Shift) : OldAnswer
}

// The days of Another day.
val OTHER_DAYS = listOf(Shift.Tomorrow, Shift.NextWeek, Shift.Month)

// "tomorrow", "next week" or "13 February".
private fun dayOf(a: OldAnswer.Another, now: Long) = a.shift.said(now).removePrefix("Moved to ")

fun answerSaid(a: OldAnswer, n: Int, now: Long) = when (a) {
    OldAnswer.Drop -> if (n == 1) "Dropped" else "$n tasks dropped"
    OldAnswer.Today -> if (n == 1) "It is on today’s list" else "$n tasks moved to today"
    is OldAnswer.Another -> if (n == 1) "Moved to ${dayOf(a, now)}" else "$n tasks moved to ${dayOf(a, now)}"
}

// One task is named, as its card may be gone or show the next one.
fun notSaved(titles: List<String>): String {
    val one = titles.singleOrNull()
    val tasks = one ?: "${countWord(titles.size)} tasks"
    val them = if (one != null) "it" else "them"
    return "$tasks could not be saved, because this phone could not write $them down."
}
