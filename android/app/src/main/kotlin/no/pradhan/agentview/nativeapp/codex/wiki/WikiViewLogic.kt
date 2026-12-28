package no.pradhan.agentview.nativeapp.codex.wiki

import io.github.anshuman13.tilework.plural
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import no.pradhan.agentview.nativeapp.codex.DAY_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.meetingTitle

private const val DAYS_PER_MONTH = 30

// What the wiki index and page views show, kept out of the Composables so it can be tested.

// A stale claim's line: its page, its age in months and how many days chats used it.
fun staleMeta(f: Row, page: String?, now: Long): String {
    val months = ((now - (f.long("at") ?: 0L)) / (DAYS_PER_MONTH * DAY_MS)).toInt()
    val used = f.long("used_count")?.takeIf { it > 0 }
    return "$page · ${plural(months, "month")}" + (used?.let { " · Used on ${plural(it.toInt(), "day")}" } ?: "")
}

fun driftMeta(
    d: Drift,
    page: String?,
    now: Long
) = "$page · ${meetingTitle(d.decision.meeting)}, ${shortDate(d.decision.at, now)}: ${d.decision.text}"

fun nextPageSort(sections: List<WikiSection>): Long =
    (
        sections.firstOrNull {
            it.name == "Pages"
        }?.pages.orEmpty().maxOfOrNull { it.long("sort") ?: 0L } ?: 0L
        ).coerceAtLeast(0L) + 1

fun citeText(page: String, f: Row, now: Long): String {
    val srcs = sourcesOf(f).map { it.label }
    val at = f.long("at")?.let { ", ${shortDate(it, now)}" } ?: ""
    return "$page: ${f.str("text") ?: ""}" + if (srcs.isNotEmpty()) " (${srcs.joinToString(", ")}$at)" else ""
}

// "2d".
fun agoShortText(t: Long, now: Long) = agoText(t, now).removeSuffix(" ago")

// A note beside a fact that may be right as well.
fun contestText(note: String, at: Long): String = buildJsonObject {
    put("by", "you")
    put("at", at)
    put("note", note)
}.toString()
