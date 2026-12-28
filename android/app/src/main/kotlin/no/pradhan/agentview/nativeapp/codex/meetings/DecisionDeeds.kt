package no.pradhan.agentview.nativeapp.codex.meetings

import io.github.anshuman13.tilework.MenuEntry
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.put
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.edited
import no.pradhan.agentview.nativeapp.codex.firstName
import no.pradhan.agentview.nativeapp.codex.liveRows
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.newCapture
import no.pradhan.agentview.nativeapp.codex.pageTitle
import no.pradhan.agentview.nativeapp.codex.splitTitle
import no.pradhan.agentview.nativeapp.codex.wiki.neverStore
import no.pradhan.agentview.nativeapp.codex.wiki.newFact
import no.pradhan.agentview.nativeapp.codex.wiki.newPage
import no.pradhan.agentview.nativeapp.codex.wiki.nextPageSort
import no.pradhan.agentview.nativeapp.codex.wiki.wikiSections

// What a decision can become: a claim to approve in the Library, or a point to raise with somebody. The same rows and
// words as the desktop's meetings/decisions.rs and meetings/deeds.rs.

private const val POINT = "point"
private const val MOST_TO_RAISE = 6

// What is said about it, and the rows it makes.
private class Deed(val said: String, val rows: List<Row> = emptyList())

private fun lowWords(t: String) = t.lowercase().split(Regex("[^\\p{L}\\p{N}]+")).filter { it.isNotEmpty() }

// A claim on the Library page that the text or the meeting names, the longest title first. Without one it proposes a
// page with the meeting's name too.
private fun toLibrary(said: String, m: Row, pages: List<Row>, now: Long): Deed {
    val title = meetingTitle(m)
    val hay = lowWords("$title $said").toSet()
    val named = liveRows(pages)
        .filter { it.profile == m.profile && (it.str("state") ?: "live") in setOf("live", "proposed") }
        .map { it to lowWords(it.title.orEmpty()) }
        .filter { (_, words) -> words.isNotEmpty() && hay.containsAll(words) }
        .maxByOrNull { (_, words) -> words.size }?.first
    val made = if (named == null) {
        newPage(title, "Pages", nextPageSort(wikiSections(pages)), m.profile, now)
            ?.let { edited(it, mapOf("state" to "proposed"), now) }
    } else {
        null
    }
    val sources = buildJsonArray {
        addJsonObject {
            put("kind", "meeting")
            put("label", title)
            m.str("calendar_url")?.takeIf { it.startsWith("https://") }?.let { put("url", it) }
        }
    }
    val fact = newFact(said, (named ?: made)?.id, m.profile, now, sources = sources.toString())
    return Deed("Proposed on ${named?.let(::pageTitle) ?: title}", listOfNotNull(made, fact))
}

private fun raise(said: String, who: String, profile: String, items: List<Row>, now: Long): Deed {
    val (title, body) = splitTitle(said)
    val name = firstName(displayName(who))
    val again = items.any {
        isPoint(it) && sameName(it.people.orEmpty(), who) && it.profile == profile && it.title == title &&
            it.text.orEmpty() == body.orEmpty()
    }
    if (again) return Deed("Already raised with $name")
    val point = newCapture(said, POINT, profile, now, extra = mapOf("source" to "raise", "people" to who))
    return Deed("Raise with $name next time", listOf(point))
}

// Who a point can wait for: the meeting's people, then those of the newest meetings.
private fun raiseTo(m: Row, meetings: List<Row>, now: Long): List<String> {
    val past = liveRows(meetings).filter { it.profile == m.profile && (it.startsAt ?: Long.MAX_VALUE) <= now }
        .sortedByDescending { it.startsAt }
    val out = mutableListOf<String>()
    for (p in (sequenceOf(m) + past).flatMap(::peopleOf)) {
        if (out.size == MOST_TO_RAISE) break
        if (out.none { sameName(it, p) }) out += p
    }
    return out
}

private fun isPoint(r: Row) = !r.deleted && r.status == POINT && !r.people.isNullOrBlank()

// The points that wait for this meeting: the first one with the person after the point was raised.
internal fun pointsFor(m: Row, items: List<Row>, meetings: List<Row>): List<Row> {
    val raisedAt = { r: Row -> r.times["source"] ?: r.updatedAt }
    return items.filter(::isPoint).filter { r ->
        liveRows(meetings).filter { x ->
            x.profile == r.profile && (x.startsAt ?: Long.MIN_VALUE) >= raisedAt(r) &&
                peopleOf(x).any { sameName(it, r.people.orEmpty()) }
        }.minByOrNull { it.startsAt!! }?.key == m.key
    }.sortedBy(raisedAt)
}

private fun Hub.run(deed: Deed) {
    val saved = deed.rows.filter { codex.add(it) }
    when {
        deed.rows.isEmpty() -> notify(deed.said)
        saved.isNotEmpty() -> notify(deed.said) { saved.forEach { codex.update(it, mapOf("deleted" to true)) } }
    }
}

internal fun libraryEntry(hub: Hub, said: String, m: Row) = MenuEntry("Put it in the Library", "book") {
    val kind = neverStore(said)
    if (kind != null) {
        hub.notify("Not saved: it contains $kind")
    } else {
        hub.run(toLibrary(said, m, hub.codex.state.value.pages, System.currentTimeMillis()))
    }
}

internal fun raiseEntries(hub: Hub, said: String, m: Row, meetings: List<Row>, now: Long): List<MenuEntry> {
    val to = raiseTo(m, meetings, now)
    return to.map { who ->
        val label = if (to.size == 1) "Bring it up next time" else "Bring it up with ${displayName(who)}"
        MenuEntry(label, "comment") {
            hub.run(raise(said, who, m.profile, hub.codex.state.value.items, System.currentTimeMillis()))
        }
    }
}
