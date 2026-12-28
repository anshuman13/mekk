package no.pradhan.agentview.nativeapp.codex.meetings

import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.mapNotNull
import no.pradhan.agentview.nativeapp.chat.chats.line
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.firstName
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle

// What to talk about in a meeting: what Mordin found from the times before, and your own points. A tick and a point of
// your own are lines of a checklist in the meeting's agenda, so that both apps have them, as in the desktop's
// meetings/talk.rs. Checked by shared/fixtures/meeting-talk.json.
data class TalkPoint(val text: String, val meta: String, val done: Boolean, val own: Boolean)

private class Item(val done: Boolean, val words: String)

private val CHECK = Regex("""^\s*- \[([ xX])](.*)$""")

private fun item(line: String): Item? = CHECK.find(line)?.let { m ->
    Item(m.groupValues[1] != " ", m.groupValues[2].trim()).takeIf { it.words.isNotEmpty() }
}

private fun same(a: String, b: String) = a.trim().lowercase() == b.trim().lowercase()

// What was found comes first, each with its tick, then the lines that only the agenda has.
fun talkPoints(found: List<Pair<String, String>>, agenda: String): List<TalkPoint> {
    val kept = agenda.lines().mapNotNull(::item)
    val theirs = found.distinctBy { it.first.trim().lowercase() }.map { (text, meta) ->
        TalkPoint(text.trim(), meta, kept.any { it.done && same(it.words, text) }, false)
    }
    val own = kept.filter { k -> theirs.none { same(it.text, k.words) } }.distinctBy { it.words.lowercase() }
    return theirs + own.map { TalkPoint(it.words, "", it.done, true) }
}

private fun withLine(agenda: String, line: String) =
    agenda.trimEnd().let { if (it.isEmpty()) line else "$it\n$line" }

// The agenda with this point ticked or not.
fun tickTalk(agenda: String, text: String, done: Boolean): String {
    val line = "- [${if (done) "x" else " "}] ${text.trim()}"
    val lines = agenda.lines()
    val mine = { l: String -> item(l)?.let { same(it.words, text) } == true }
    return if (lines.none(mine)) {
        withLine(agenda, line)
    } else {
        lines.dropLastWhile { it.isEmpty() }.joinToString("\n") { if (mine(it)) line else it }
    }
}

// The agenda with a point of your own, or null when it has no words or stands there already.
fun addTalk(agenda: String, text: String): String? {
    val words = text.split(Regex("\\s+")).filter { it.isNotEmpty() }.joinToString(" ")
    val there = agenda.lines().mapNotNull(::item).any { same(it.words, words) }
    return if (words.isEmpty() || there) null else withLine(agenda, "- [ ] $words")
}

fun removeTalk(agenda: String, text: String): String = agenda.lines().dropLastWhile { it.isEmpty() }
    .filterNot { l -> item(l)?.let { same(it.words, text) } == true }.joinToString("\n")

fun talkList(title: String, points: List<TalkPoint>): String =
    "# $title\n\n${points.joinToString("\n") { "- [${if (it.done) "x" else " "}] ${it.text}" }}\n"

// The points to raise, then the open actions and the open questions of the last meetings with the same people or title.
internal fun talkFound(prep: MeetingPrep, now: Long): List<Pair<String, String>> {
    val raised = prep.points.map { r ->
        taskTitle(r) to "To bring up with ${firstName(displayName(r.people.orEmpty()))}"
    }
    val on = { m: Row -> m.startsAt?.let { shortDay(it, now) }.orEmpty() }
    val promised = prep.prior.flatMap { p ->
        p.open.map { r ->
            val who = r.str("assignee")?.ifBlank { null }?.let { firstName(displayName(it)) } ?: "You"
            taskTitle(r) to "$who promised, ${on(p.meeting)}"
        }
    }
    return raised + promised + prep.questions.map { it.text to "Open since ${on(it.meeting)}" }
}
