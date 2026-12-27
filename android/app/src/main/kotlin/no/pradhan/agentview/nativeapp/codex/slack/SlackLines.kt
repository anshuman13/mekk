package no.pradhan.agentview.nativeapp.codex.slack

import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.weekStart

// The Slack briefs read as lines under what they are: what was decided, what was said to all and what nobody answered.
// The desktop has the same in hub/summary/read.rs.

private val LINK = Regex("""\(?\[([^\]]*)]\((https?://[^)\s]+)\)\)?""")

// The time of a message in its address, in seconds.
private val SENT = Regex("""/p(\d{10})\d{6}""")

// What waits for you is in Needs you.
private const val WAITS = "Needs you"

// As briefs from before 27 Dec 2026 call it.
private const val FOLLOWS = "Worth following"
private const val TO_ALL = "Said to all"
private const val SECOND_MS = 1_000L

// who said it and where: "Ada in #rollout".
data class SlackLine(val text: String, val who: String, val url: String?, val at: Long?)

data class SlackPart(val name: String, val lines: List<SlackLine>)

private fun chatId(url: String?) =
    url?.substringAfter("/archives/", "")?.takeWhile { it !in "/?#" }?.ifEmpty { null }

private fun placeOf(url: String?, chats: List<Row>): String? {
    val id = chatId(url) ?: return null
    val chat = chats.firstOrNull { chatId(it.str("url")) == id }?.takeIf { it.str("kind") == "channel" }
    return chat?.let { "in #${it.str("name").orEmpty().trimStart('#')}" }
}

private fun lineOf(said: String, chats: List<Row>): SlackLine {
    val link = LINK.findAll(said).lastOrNull()
    val (name, url) = link?.destructured?.let { (name, url) -> name.trim() to url } ?: ("" to null)
    // A link in the middle of a line keeps its words.
    val ends = link != null && said.substring(link.range.last + 1).trim(' ', '.').isEmpty()
    val text = if (link != null && ends) said.substring(0, link.range.first) else said
    val who = name.takeIf { ends && it.isNotEmpty() && !it.equals("link", ignoreCase = true) }
    return SlackLine(
        text.replace(LINK, "$1").replace("**", "").replace("`", "").trim(),
        listOfNotNull(who, placeOf(url, chats)).joinToString(" "),
        url,
        url?.let { SENT.find(it) }?.groupValues?.get(1)?.toLongOrNull()?.times(SECOND_MS)
    )
}

private fun headOf(line: String): String {
    val name = line.trimStart('#').trim().trim('*').trimEnd(':').trim()
    return if (name == FOLLOWS) TO_ALL else name
}

// The lines of the briefs by heading, in the order the headings first come up. A line that two briefs have stands once.
fun slackParts(briefs: List<Row>, chats: List<Row>): List<SlackPart> {
    val out = LinkedHashMap<String, MutableList<SlackLine>>()
    for (b in briefs) {
        var head = TO_ALL
        for (line in b.str("text").orEmpty().lines().map(String::trim).filter(String::isNotEmpty)) {
            val said = line.removePrefix("- ").removePrefix("* ")
            if (said == line) {
                head = headOf(line)
                continue
            }
            val read = lineOf(said, chats)
            val lines = out.getOrPut(head) { mutableListOf() }
            if (read.text.isNotEmpty() && lines.none { it.text == read.text }) lines += read
        }
    }
    return out.filter { (name, lines) -> name != WAITS && lines.isNotEmpty() }.map { (name, l) -> SlackPart(name, l) }
}

// The Slack briefs of today, or of the week with today in it, the newest first.
fun slackBriefs(briefs: List<Row>, week: Boolean, now: Long): List<Row> {
    val from = if (week) weekStart(now) else dayStart(now)
    return briefs.filter {
        !it.deleted && it.str("kind") == "slack" && (it.long("to_at") ?: 0L) >= from && !it.str("text").isNullOrBlank()
    }.sortedByDescending { it.long("to_at") }
}
