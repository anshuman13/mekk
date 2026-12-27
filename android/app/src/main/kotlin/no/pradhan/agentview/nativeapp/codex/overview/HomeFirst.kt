package no.pradhan.agentview.nativeapp.codex.overview

import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.codex.HOUR_MS
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.atHour
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.codexZone
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.net.protocolJson
import java.time.Instant

// What needs you first, until when it can be put off, and the words of an ask. The desktop has the same in
// hub/home/first.rs; both run shared/fixtures/home-first.json.

private const val HALF_HOUR_MS = 30 * MINUTE_MS

const val FULL = "full"

// In the order of what waits. Failed is a chat and Built a build that ended, which only the brief makes cards. After is
// a meeting that is over, Drafted an ask with a reply that can be sent, Old the question about tasks that kept sliding,
// Due a task of today that only the brief makes a card.
enum class NeedKind { Chat, Failed, Built, After, Drafted, Ask, Confirm, Unsure, Old, Due, Setup }

// by is when a person needs the answer, follows the card it comes right after, brief its place in the
// brief of the morning, which goes before the kind.
data class Waiter(
    val key: String,
    val kind: NeedKind,
    val at: Long,
    val by: Long? = null,
    val follows: String? = null,
    val brief: Int? = null
)

// connections is what needs a new sign-in or fails, away what was put off and until when.
class Waiting(
    val full: Boolean = false,
    val connections: List<String> = emptyList(),
    val needs: List<Waiter> = emptyList(),
    val away: Map<String, Long> = emptyMap()
)

private fun inOrder(needs: List<Waiter>): List<Waiter> {
    val sorted = needs.sortedWith(
        compareBy<Waiter> { it.brief ?: Int.MAX_VALUE }.thenBy { it.kind }.thenBy { it.by ?: Long.MAX_VALUE }
            .thenByDescending { it.at }.thenBy { it.key }
    )
    val keys = sorted.map { it.key }.toSet()
    val (after, own) = sorted.partition { it.follows in keys }
    return own.flatMap { n -> listOf(n) + after.filter { it.follows == n.key } }
}

// The keys of what needs you now, the first one on top. A meeting you joined comes last while it is on.
fun firstOf(w: Waiting, now: Long): List<String> {
    val here = { key: String -> (w.away[key] ?: 0L) <= now }
    val needs = inOrder(w.needs.filter { here(it.key) })
    return listOf(FULL).filter { w.full } + w.connections.filter(here) + needs.map { it.key }
}

private const val NOON_HOUR = 13
private const val EVENING_HOUR = 18
private const val MORNING_HOUR = 8

// When Mordin brings a thing up, kept as JSON in the item's focus: why it matters then, what the person asks and when
// they need the answer.
@Serializable
data class Focus(val at: Long = 0, val why: String? = null, val ask: String? = null, val by: Long? = null)

fun focusOf(r: Row): Focus? = r.focus?.let { runCatching { protocolJson.decodeFromString<Focus>(it) }.getOrNull() }

// Until when a thing stays quiet, null once it is up. What Mordin did not judge within an hour comes up by itself.
fun comesUp(made: Long, focus: Long?, off: Long?, always: Boolean, now: Long): Long? {
    val held = if (always) 0L else focus ?: (made + HOUR_MS)
    return maxOf(held, off ?: 0L).takeIf { it > now }
}

// The tasks of a meeting always show.
fun comesUp(r: Row, now: Long): Long? =
    comesUp(r.madeAt, focusOf(r)?.at, r.snoozedUntil, !r.meetingId.isNullOrEmpty(), now)

private fun sameDate(a: Long, b: Long) = dayStart(a) == dayStart(b)

// "noon" or "14:30".
fun hourWord(at: Long) = clock(at).let { if (it == "12:00") "noon" else it }

// The choices of Later. When a person needs the answer by a time, only times before it.
fun laterTimes(now: Long, by: Long?): List<Pair<String, Long>> {
    if (by == null || by <= now) return laterTimes(now)
    return if (sameDate(by, now)) timesBefore(by, now) else laterTimes(now).filter { it.second < by }
}

private fun timesBefore(by: Long, now: Long): List<Pair<String, Long>> {
    val soon = listOf("In half an hour" to now + HALF_HOUR_MS, "In an hour" to now + HOUR_MS).filter { it.second < by }
    val last = by - HALF_HOUR_MS
    val just = "Just before ${hourWord(by)}" to last
    return soon + listOf(just).filter { last > (soon.lastOrNull()?.second ?: now) }
}

// The choices of Later. A part of today that is less than an hour away is left out.
fun laterTimes(now: Long): List<Pair<String, Long>> {
    val day = Instant.ofEpochMilli(now).atZone(codexZone).toLocalDate()
    val hour = now + HOUR_MS
    val (noon, evening) = atHour(day, NOON_HOUR) to atHour(day, EVENING_HOUR)
    val part = when {
        hour < noon -> "This afternoon" to noon
        hour < evening -> "This evening" to evening
        else -> null
    }
    return listOfNotNull("In an hour" to hour, part, "Tomorrow" to atHour(day.plusDays(1), MORNING_HOUR))
}

private val ENDS = setOf('.', '?', '!', '…')

fun sentence(text: String) = text.trim().let { if (it.lastOrNull() in ENDS) it else "$it." }

private val REPLY_TO = Regex("^(?i:reply|respond|answer) to (.+)$")

// More capitalised words are the rest of the name.
private val ABOUT = Regex("^(?: \\p{Lu}\\S*?)*(, |: | about )(.+)$")

// What an ask says: who asks, about what when its title has it, and the line under that. who is the first name, people
// everyone who waits.
fun askWords(who: String, people: String, title: String, text: String): Pair<String, String> {
    val body = text.trim()
    val (head, said) = askHead(who, people, title.trim())
    return head to (if (body.isEmpty() || body == title.trim()) said else body)
}

private fun askHead(who: String, people: String, title: String): Pair<String, String> {
    val to = REPLY_TO.find(title)?.groupValues?.get(1).orEmpty()
    val about = if (to.startsWith(who)) ABOUT.find(to.removePrefix(who)) else null
    return when {
        people.isNotEmpty() && to.trimEnd('.') == people -> "$who waits for a reply" to ""
        about == null -> "$who asks" to sentence(title)
        about.groupValues[1] == " about " -> "$who asks about ${about.groupValues[2].trimEnd { it in ENDS }}" to ""
        else -> "$who asks" to sentence(about.groupValues[2]).replaceFirstChar(Char::uppercase)
    }
}
