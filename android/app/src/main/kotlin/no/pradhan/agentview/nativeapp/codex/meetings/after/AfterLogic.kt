package no.pradhan.agentview.nativeapp.codex.meetings.after

import androidx.compose.runtime.getValue
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.serialization.json.put
import no.pradhan.agentview.nativeapp.app.text
import no.pradhan.agentview.nativeapp.chat.buildpage.said
import no.pradhan.agentview.nativeapp.chat.transcript.Transcript
import no.pradhan.agentview.nativeapp.chat.transcript.s
import no.pradhan.agentview.nativeapp.codex.DAY_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayIn
import no.pradhan.agentview.nativeapp.codex.daysFrom
import no.pradhan.agentview.nativeapp.codex.firstName
import no.pradhan.agentview.nativeapp.codex.liveRows
import no.pradhan.agentview.nativeapp.codex.meetingTitle
import no.pradhan.agentview.nativeapp.codex.meetings.MState
import no.pradhan.agentview.nativeapp.codex.meetings.displayName
import no.pradhan.agentview.nativeapp.codex.meetings.longDay
import no.pradhan.agentview.nativeapp.codex.meetings.meetingState
import no.pradhan.agentview.nativeapp.codex.meetings.nameOf
import no.pradhan.agentview.nativeapp.codex.meetings.peopleOf
import no.pradhan.agentview.nativeapp.codex.meetings.roomLeftOpen
import no.pradhan.agentview.nativeapp.codex.meetings.sameName
import no.pradhan.agentview.nativeapp.codex.shownTitle
import no.pradhan.agentview.nativeapp.codex.tasks.dayTimeWords
import no.pradhan.agentview.nativeapp.codex.tasks.taskTitle
import no.pradhan.agentview.nativeapp.codex.tasks.titleEdit
import no.pradhan.agentview.nativeapp.travel.Notes

// What the page of a meeting that is over says and offers: its parts, the tasks to approve, why there is no summary and
// who a task can go to. Checked by shared/fixtures/after-meeting.json, which the Mac's meetings/after/rules.rs runs
// too.

private const val PEOPLE = 6
private const val PEOPLE_DAYS = 90
private const val ROOM_DAYS = 7

// The person a task was given to was not told.
const val NOT_TOLD = "not-told"

// A meeting of the calendar that has ended, with other people in it: it has the page of a meeting that is over.
fun isOver(m: Row, now: Long) = meetingState(m, now) !in setOf(MState.Upcoming, MState.Live, MState.Manual)

fun hasSummary(m: Row) = !m.str("summary").isNullOrBlank()

// A page behind the meeting's own. code is its name in a route, as the Mac's Back and Forward have it.
enum class AfterPart(val label: String, val code: String) {
    FollowUp("Write to everybody", "follow-up"),
    Transcript("What was said", "transcript"),
    Notes("My notes", "notes");

    companion object {
        fun of(code: String) = entries.firstOrNull { it.code == code }
    }
}

private const val PART = "part="

fun partRoute(m: Row, part: AfterPart) = "meeting:${m.key}#$PART${part.code}"

// The page behind the meeting's own that a route leads to. A line that was said is on the page of the transcript.
fun partOf(route: String): AfterPart? {
    val anchor = route.substringAfter('#', "")
    return when {
        !route.startsWith("meeting:") -> null
        anchor.startsWith("said=") -> AfterPart.Transcript
        anchor.startsWith(PART) -> AfterPart.of(anchor.removePrefix(PART))
        else -> null
    }
}

// "Today 10:30 to 11:00", or "Ended at 11:00" while there is no summary.
fun whenLine(m: Row, now: Long): String {
    val from = m.startsAt ?: return ""
    val to = m.endsAt
    val today = daysFrom(from, now) == 0L
    val day = if (today) "Today" else dayIn(from, now, "EEE d MMM")
    val end = to?.takeIf { it > from }?.let { " to ${clock(it)}" }.orEmpty()
    return if (today && !hasSummary(m)) "Ended at ${clock(to ?: from)}" else "$day ${clock(from)}$end"
}

private fun isYes(r: Row) = r.status == "open" || r.status == "done"

// A task you gave to somebody else.
fun isGiven(r: Row) = isYes(r) && !r.str("assignee").isNullOrBlank()

// Yours since you added it.
fun isMine(r: Row) = isYes(r) && r.str("assignee").isNullOrBlank()

// Tasks to approve: what is probably yours, then what nobody took.
fun toApprove(actions: List<Row>) = listOf("suggested", "unassigned").flatMap { s -> actions.filter { it.status == s } }

// What was changed of a task to approve. It still waits for a yes after it.
fun changePatch(r: Row, title: String, at: Long?): Map<String, Any?> = buildMap {
    val typed = title.trim()
    if (typed.isNotEmpty() && typed != taskTitle(r)) {
        put("title", titleEdit(shownTitle(r)).copy(text = typed).title)
    }
    if (at != r.at) put("at", at)
}

// The muted line under a task to approve.
fun approveLine(r: Row, now: Long): String? = listOfNotNull(
    r.at?.let { at -> dayTimeWords(at, now).replaceFirstChar { it.uppercase() } },
    "Nobody took it".takeIf { r.status == "unassigned" }
).joinToString(", ").ifEmpty { null }

// What a look for the recording is for.
sealed interface Look {
    data object Recording : Look
    data object Notes : Look

    // Another kind of summary, by its name.
    data class Kind(val name: String) : Look
}

enum class LookPress(val label: String) { Again("Look again"), Stop("Stop"), UseNotes("Make it from my notes") }

// What stands in for the summary. The first press is the main one when it is led.
data class Missing(
    val line: String,
    val presses: List<LookPress>,
    val failed: Boolean = false,
    val led: Boolean = false
)

// Why a meeting that is over has no summary. look is the one that runs, nothing says the last one found nothing and
// notes that you wrote some.
fun missingSummary(m: Row, look: Look?, nothing: Boolean, notes: Boolean): Missing {
    val why = m.str("why")?.trim().orEmpty()
    val offer = listOfNotNull(LookPress.UseNotes.takeIf { notes }, LookPress.Again)
    fun said(line: String) = Missing(line, offer, led = notes)
    return when {
        look != null -> Missing(lookLine(look), listOf(LookPress.Stop))
        m.str("transcript") == "failed" -> Missing(
            "The summary could not be made: ${why.ifEmpty { "Something went wrong" }}",
            offer.reversed(),
            failed = true,
            led = true
        )
        m.str("transcript") == "missing" -> said("Nobody recorded this meeting, so there is no summary.")
        m.str("transcript") in setOf("done", "notes") -> said("This meeting has no summary.")
        why.isNotEmpty() -> Missing("$why. Mekk looks again then.", listOf(LookPress.Again))
        nothing -> said("Mekk found no recording yet and keeps looking.")
        else -> Missing("Mekk is still looking for the recording.", listOf(LookPress.Again))
    }
}

private fun lookLine(look: Look) =
    if (look == Look.Notes) "Making a summary from your notes" else "Looking for the recording"

// What the page says over the old summary while a new one is made.
fun remakingLine(look: Look) =
    if (look is Look.Kind) "The summary is made again as ${look.name}" else "The summary is made again"

// For a week the page asks whether you were on the room's microphone, then only the menu does.
fun asksRoom(m: Row, now: Long) = roomLeftOpen(m, now) && (m.endsAt ?: m.startsAt ?: 0L) > now - ROOM_DAYS * DAY_MS

// Somebody a task can go to, and whether they were in the meeting.
data class Someone(val name: String, val there: Boolean)

private fun distinctNames(all: List<Someone>) =
    all.fold(emptyList<Someone>()) { out, s -> if (out.any { sameName(it.name, s.name) }) out else out + s }

private fun guestsOf(m: Row, meetings: List<Row>) =
    distinctNames(peopleOf(m).map { Someone(nameOf(meetings, it), true) })

// The meeting's people, then those you had the most meetings with in the last 90 days.
fun whoFirst(m: Row, meetings: List<Row>, now: Long): List<Someone> {
    val met = HashMap<String, Int>()
    val since = now - PEOPLE_DAYS * DAY_MS
    for (p in liveRows(meetings).filter { (it.startsAt ?: 0L) in since + 1..now }.flatMap(::peopleOf)) {
        val name = met.keys.firstOrNull { sameName(it, p) } ?: displayName(p)
        met[name] = (met[name] ?: 0) + 1
    }
    val most = met.keys.sortedWith(compareBy({ -met.getValue(it) }, { it.lowercase() }))
    return distinctNames(guestsOf(m, meetings) + most.map { Someone(it, false) }).take(PEOPLE)
}

// Everybody whose name has what was typed: the meeting's people, then those of all meetings and
// tasks by name.
fun whoNamed(typed: String, m: Row, meetings: List<Row>, items: List<Row>): List<Someone> {
    val all = liveRows(meetings).flatMap(::peopleOf) + liveRows(items).mapNotNull { it.str("assignee") }
    val rest = all.filter { it.isNotBlank() }.distinct().map { Someone(displayName(it), false) }
    val word = typed.trim().lowercase()
    return distinctNames(guestsOf(m, meetings) + rest.sortedBy { it.name.lowercase() })
        .filter { word in it.name.lowercase() }
}

private fun withTag(r: Row, tag: String, on: Boolean): String? {
    val others = r.tags.orEmpty().split(' ').filter { it.isNotEmpty() && it != tag }
    return (if (on) others + tag else others).joinToString(" ").ifEmpty { null }
}

fun givePatch(r: Row, who: String): Map<String, Any?> =
    mapOf("status" to "open", "assignee" to who, "tags" to withTag(r, NOT_TOLD, true))

fun toldPatch(r: Row): Map<String, Any?> = mapOf("tags" to withTag(r, NOT_TOLD, false))

fun isUntold(r: Row) = isGiven(r) && r.status == "open" && NOT_TOLD in r.tags.orEmpty().split(' ')

// The task that was given last and whose new owner was not told.
fun untoldOf(actions: List<Row>) = actions.filter(::isUntold).maxByOrNull { it.updatedAt }

private fun ownerOf(r: Row) = firstName(displayName(r.str("assignee").orEmpty()))

fun untoldLine(r: Row) = "${ownerOf(r)} does this now, and was not told yet"

// The message for the person a task was given to.
fun giveMessage(r: Row, m: Row, now: Long): String {
    val day = m.startsAt?.let { " on ${longDay(it, now)}" }.orEmpty()
    val due = r.at?.let { " It is due ${dayTimeWords(it, now)}." }.orEmpty()
    return "Hi ${ownerOf(r)}, this came out of ${meetingTitle(m)}$day: ${taskTitle(r).trimEnd('.')}.$due"
}
