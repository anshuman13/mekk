package no.pradhan.agentview.nativeapp.codex.needs

import no.pradhan.agentview.nativeapp.codex.DAY_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.WORK
import no.pradhan.agentview.nativeapp.codex.meetings.MState
import no.pradhan.agentview.nativeapp.codex.meetings.jsonList
import no.pradhan.agentview.nativeapp.codex.meetings.meetingState
import no.pradhan.agentview.nativeapp.codex.meetings.meetings
import no.pradhan.agentview.nativeapp.codex.overview.actionsOf
import no.pradhan.agentview.nativeapp.codex.tasks.matchesProfile
import no.pradhan.agentview.nativeapp.codex.tasks.waitsOnOther
import no.pradhan.agentview.nativeapp.codex.uniqueEvents

// The meetings whose summary is ready.

fun decisionsOf(m: Row) = jsonList(m.str("decisions")).map { it.trim() }.filter { it.isNotEmpty() }

private fun readyAt(m: Row) = m.times["summary"] ?: m.endsAt ?: m.startsAt ?: 0L

private fun isReady(m: Row, now: Long) =
    meetingState(m, now) == MState.Done && !m.str("summary").isNullOrBlank() && now - readyAt(m) < DAY_MS

private fun isMine(r: Row) = (r.status == "suggested" || r.status == "open") && !waitsOnOther(r)

// The meetings whose summary came in the last day, the first that ended first. said: the ones you are done with.
fun afterCards(rows: CardRows, profile: String?, now: Long, said: Set<String>): List<Card.After> {
    val ended = rows.meetings.filter {
        !it.deleted && matchesProfile(profile, it) && (it.endsAt ?: it.startsAt ?: Long.MAX_VALUE) <= now
    }
    // The actions of a meeting on both calendars belong to work.
    return uniqueEvents(ended.sortedBy { it.profile != WORK })
        .filter { it.key !in said && isReady(it, now) }
        .sortedBy { it.endsAt ?: it.startsAt }
        .map { m -> Card.After(m, actionsOf(rows.items, m).filter(::isMine)) }
        .filter { it.actions.isNotEmpty() || decisionsOf(it.row).isNotEmpty() }
}
