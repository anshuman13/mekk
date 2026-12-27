package no.pradhan.agentview.nativeapp.codex.overview

import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.setup.SetupRow
import no.pradhan.agentview.nativeapp.codex.setup.button
import no.pradhan.agentview.nativeapp.codex.shownTitle
import no.pradhan.agentview.nativeapp.codex.tasks.taskOrigin
import no.pradhan.agentview.nativeapp.codex.tasks.withoutEstimate
import no.pradhan.agentview.nativeapp.ui.UNTITLED

// The words for what needs you.

fun needTitle(n: Need) = when (n) {
    is Need.Chat -> n.chat.title.ifBlank { UNTITLED }
    is Need.Ask -> withoutEstimate(shownTitle(n.row))
    is Need.Confirm -> withoutEstimate(shownTitle(n.row))
}

// Slack gives a full name, of which the first word is enough in a row.
fun shortPerson(r: Row) = askPerson(r).let { if (r.source == "slack") it.substringBefore(' ') else it }

// The title of the meeting a task came from, or "Slack · Ada".
fun originOf(r: Row, titles: (String) -> String?) =
    taskOrigin(r.meetingId?.ifEmpty { null }?.let { "${r.profile}:$it" }, r.source, r.people, meetingTitle = titles)

internal fun joined(vararg parts: String?) = parts.filterNot { it.isNullOrEmpty() }.joinToString(" · ")

// When a meeting that is on or starts within the hour is: "Now, until 22:35" or "In 12 min, until 22:35".
fun soonLine(m: Row, now: Long): String {
    val left = (m.startsAt ?: now) - now
    val start = if (left <= 0) "Now" else "In ${(left + MINUTE_MS - 1) / MINUTE_MS} min"
    return start + m.endsAt?.let { ", until ${clock(it)}" }.orEmpty()
}

private const val CALENDAR = "calendar:"
private const val SCAN = "scan:"

fun isCalendar(row: String) = row.startsWith(SCAN + CALENDAR)

// A part that was never set up is only in Status, except the sign-in no chat starts without.
fun isFault(r: SetupRow) = r.state != "missing" || r.button?.kind == "signin"
