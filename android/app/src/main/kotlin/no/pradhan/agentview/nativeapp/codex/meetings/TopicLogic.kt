package no.pradhan.agentview.nativeapp.codex.meetings

import androidx.compose.runtime.getValue
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.serialization.json.JsonNull
import no.pradhan.agentview.nativeapp.app.hub.answer
import no.pradhan.agentview.nativeapp.chat.buildpage.said
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.SYNCED_FIELDS
import no.pradhan.agentview.nativeapp.codex.edited
import no.pradhan.agentview.nativeapp.codex.liveRows
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.sessions.since

// The topics you follow over many meetings, each a brief on Mordin's Mac so that both apps have it, and what you said
// about a decision that may have changed. The desktop has the same in hub/meetings/topics.rs and decisions.rs.

private const val TOPIC = "topic"
private const val SETTLED = "settled"
const val BOTH_HOLD = "both"
const val LATER_HOLDS = "later"

fun followedTopics(briefs: List<Row>): List<Row> =
    briefs.filter { !it.deleted && it.str("kind") == TOPIC && !it.str("text").isNullOrBlank() }
        .sortedBy { topicName(it).lowercase() }

fun topicName(topic: Row) = topic.str("text").orEmpty().trim()

private val WORD = Regex("""[\p{L}\p{N}]+""")

private fun wordsOf(text: String) = WORD.findAll(text.lowercase()).map { it.value }.toList()

private fun has(text: String, words: List<String>) = text.lowercase().let { low -> words.all { it in low } }

private fun newBrief(id: String, profile: String, now: Long, patch: Map<String, Any?>): Row {
    val blank = Row(
        "briefs",
        id,
        profile,
        updatedAt = now,
        f = SYNCED_FIELDS.getValue("briefs").associateWith { JsonNull }
    )
    return edited(blank, patch + ("deleted" to false), now)
}

// Null when there is no word in it or it is followed already.
fun newTopic(typed: String, briefs: List<Row>, now: Long): Row? {
    val words = wordsOf(typed).joinToString(" ")
    val there = followedTopics(briefs).any { wordsOf(topicName(it)).joinToString(" ") == words }
    if (words.isEmpty() || there) return null
    return newBrief("$TOPIC:$words", "personal", now, mapOf("kind" to TOPIC, "text" to typed.trim(), "to_at" to now))
}

// What is written about a meeting.
private val WRITTEN = listOf("title", "notes", "summary", "decisions")

class TopicFacts(
    val meetings: List<Row>,
    val decided: List<LoggedDecision>,
    val questions: List<Question>,
    val claims: List<Row>
)

// heard has the keys of the meetings where the words were said.
fun topicFacts(
    name: String,
    meetings: List<Row>,
    facts: List<Row>,
    log: List<LoggedDecision>,
    questions: List<Question>,
    heard: Set<String>
): TopicFacts {
    val words = wordsOf(name)
    val written = { m: Row -> WRITTEN.joinToString(" ") { m.str(it).orEmpty() } }
    val of = liveRows(meetings).filter { it.key in heard || has(written(it), words) }.sortedByDescending { it.startsAt }
    val claims = liveRows(facts).filter {
        it.str("superseded_by").isNullOrEmpty() && has(it.str("text").orEmpty(), words)
    }
    return TopicFacts(
        of,
        log.filter { has("${it.text} ${meetingTitle(it.meeting)}", words) },
        questions.filter { has("${it.text} ${meetingTitle(it.meeting)}", words) },
        claims.sortedByDescending { it.updatedAt }
    )
}

// How much on a topic is newer than your last look at it.
fun freshOn(topic: Row, t: TopicFacts, now: Long): Int {
    val fresh = ((topic.long("to_at") ?: 0L) + 1)..now
    return t.meetings.count { (it.startsAt ?: 0L) in fresh } +
        t.decided.count { (it.meeting.startsAt ?: 0L) in fresh } + t.claims.count { it.updatedAt in fresh }
}

// "In 4 meetings since November".
fun topicLine(meetings: List<Row>, now: Long): String {
    val since = meetings.mapNotNull { it.startsAt }.minOrNull()?.let { " since ${monthName(it, now)}" }.orEmpty()
    return "In ${if (meetings.size == 1) "1 meeting" else "${meetings.size} meetings"}$since"
}

class RepeatingMeeting(val key: String, val title: String, val often: String)

// The meetings that come back, the one met last first.
fun repeatingMeetings(meetings: List<Row>, now: Long): List<RepeatingMeeting> {
    val inside = inSeries(meetings)
    val groups = liveRows(meetings).filter { it.key in inside }.groupBy(::seriesKeyOf)
    return groups.map { (key, all) ->
        val rows = all.sortedByDescending { it.startsAt }
        val next = rows.lastOrNull { (it.startsAt ?: 0L) > now }
        val last = rows.firstOrNull { (it.startsAt ?: 0L) <= now }
        (last?.startsAt ?: 0L) to RepeatingMeeting(key, meetingTitle(last ?: rows[0]), oftenOf(rows, next))
    }.sortedWith(compareBy({ -it.first }, { it.second.title })).map { it.second }
}

// "Every Monday", or nothing when it has no rhythm.
fun oftenOf(members: List<Row>, next: Row?): String =
    rhythmOf(members, next).takeIf { it.startsWith("Every") }?.substringBefore(" at ").orEmpty()

private fun settledId(meeting: Row, said: String) = "$SETTLED:${meeting.id}:${said.trim().lowercase()}"

fun settleDecision(d: LoggedDecision, holds: String, now: Long): Row =
    newBrief(settledId(d.meeting, d.text), d.meeting.profile, now, mapOf("kind" to SETTLED, "text" to holds))

// The decisions with what you answered: one that both hold is not marked, and one that a later one replaced says so.
fun settled(log: List<LoggedDecision>, briefs: List<Row>): List<LoggedDecision> {
    val holds = briefs.filter { !it.deleted && it.str("kind") == SETTLED }.associate { it.key to it.str("text") }
    if (holds.isEmpty()) return log
    return log.map { d ->
        val answer = holds["${d.meeting.profile}:${settledId(d.meeting, d.text)}"]
        if (d.newer == null || answer == null) d else d.settled(answer == LATER_HOLDS)
    }
}
