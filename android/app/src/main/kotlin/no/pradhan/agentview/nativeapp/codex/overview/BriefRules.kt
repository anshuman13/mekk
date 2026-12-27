package no.pradhan.agentview.nativeapp.codex.overview

import io.github.anshuman13.tilework.plural
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.decodeFromJsonElement
import no.pradhan.agentview.nativeapp.codex.DAY_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.WORK
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayEnd
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.daysFrom
import no.pradhan.agentview.nativeapp.codex.tasks.matchesProfile
import no.pradhan.agentview.nativeapp.net.protocolJson

// The rules of the morning brief, which Mordin stores as one row for work and one for personal (docs/assistant.md). The
// desktop has the same in hub/home/rules.rs; both run shared/fixtures/morning-brief.json.

// One line for several chats, as an older hub writes it.
private const val CHATS = "chats"

// One thing of the brief. key is its card; n its place over work and personal; slot the free time a task fits
// in; chats the live chat it is about.
@Serializable
data class BriefLine(
    val key: String,
    val title: String,
    val n: Int = 0,
    val why: String = "",
    val slot: List<Long> = emptyList(),
    val chats: List<String> = emptyList()
)

// Null when it is not a list. A line of an older hub has no key and is left out.
private fun linesIn(json: String?): List<BriefLine>? = runCatching {
    (protocolJson.parseToJsonElement(json.orEmpty()) as JsonArray).mapNotNull {
        runCatching { protocolJson.decodeFromJsonElement<BriefLine>(it) }.getOrNull()
    }
}.getOrNull()

// The lines of the day's rows in their order, each once; null when none can be read.
fun briefLines(rows: List<String?>): List<BriefLine>? {
    val read = rows.mapNotNull(::linesIn)
    return if (read.isEmpty()) null else read.flatten().flatMap(::oneEach).distinctBy { it.key }.sortedBy { it.n }
}

// The chats of an older hub's one line, without a title, which briefLeft gives them.
private fun oneEach(l: BriefLine) = if (l.key != CHATS) {
    listOf(l)
} else {
    l.chats.map { l.copy(key = "chat:$it", title = "", why = "It can't go on without you.", chats = listOf(it)) }
}

// What still waits. open are the cards, chats those that wait, by id and title.
fun briefLeft(lines: List<BriefLine>, open: Set<String>, chats: Map<String, String>): List<BriefLine> =
    lines.filter { it.key in open }.mapNotNull { l ->
        if (l.title.isNotEmpty()) return@mapNotNull l
        l.chats.firstNotNullOfOrNull(chats::get)?.let { l.copy(title = "$it waits for you") }
    }

// What a quiet brief says. meetings are by start.
fun nothingWaits(meetings: List<Pair<String, Long>>, now: Long): String {
    val today = meetings.filter { it.second in dayStart(now) until dayEnd(now) }
    val (title, at) = today.firstOrNull { it.second > now } ?: return "Nothing waits for you."
    val which = if (today.first().second > now) "first" else "next"
    return "Nothing waits for you. The $which meeting is $title at ${clock(at)}."
}

// How old a calendar is that could not be read.
fun lastRead(profile: String, at: Long, now: Long): String {
    val days = -daysFrom(at, now).toInt()
    val ago = when (days) {
        0 -> "at ${clock(at)}"
        1 -> "yesterday at ${clock(at)}"
        else -> "${plural(days, "day")} ago"
    }
    return "Your $profile calendar was last read $ago."
}

// The briefs by the start of their day, the work one first.
fun briefsByDay(briefs: List<Row>, profile: String?): Map<Long, List<Row>> = briefs
    .filter { !it.deleted && it.str("kind") == "morning" && it.long("from_at") != null && matchesProfile(profile, it) }
    .sortedBy { it.profile != WORK }.groupBy { it.long("from_at") ?: 0L }

// The things of today's brief, null when there is none.
fun briefToday(briefs: List<Row>, profile: String?, now: Long): List<BriefLine>? =
    todaysBriefs(briefs, profile, now)?.let { day -> briefLines(day.map { it.str("rows") }) }

private fun todaysBriefs(briefs: List<Row>, profile: String?, now: Long): List<Row>? {
    val recent = briefs.filter { (it.long("from_at") ?: 0L) > now - 2 * DAY_MS }
    return briefsByDay(recent, profile)[dayStart(now)]
}

// Today's brief to greet with, null when it has nothing in it. One of an earlier day can no longer be read.
fun briefToGreet(briefs: List<Row>, profile: String?, now: Long): Row? =
    todaysBriefs(briefs, profile, now)?.first()?.takeIf { !briefToday(briefs, profile, now).isNullOrEmpty() }
