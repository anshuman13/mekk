package no.pradhan.agentview.nativeapp.codex.jobs

import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.atHour
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.overview.SyncPaused
import no.pradhan.agentview.nativeapp.codex.tasks.firstLine
import no.pradhan.agentview.nativeapp.net.LiveChat
import java.time.LocalDate

// shared/chat/crons.ts ChatCron: a repeating check or timer an agent set in a chat. chat is the live chat's id.
@Serializable
data class ChatCron(val chat: String, val text: String = "", val repeats: Boolean = false, val next: Long? = null)

// What the In chats rows need of an open chat, so the page is not drawn again for each new line of a working one.
data class OpenChat(val id: String, val title: String, val session: String, val running: Boolean)

fun openChats(live: List<LiveChat>): List<OpenChat> =
    live.mapNotNull { c -> c.sessionId?.let { OpenChat(c.id, c.title, it, c.running) } }

class RoutineNav(val onBack: () -> Unit, val onOpen: (Row) -> Unit, val onChat: (String) -> Unit)

data class ChatTimer(val chat: OpenChat, val cron: ChatCron)

class RoutineGroups(val routines: List<Row>, val inChats: List<ChatTimer>, val folded: List<Row>)

private val ONCE = Regex("^once (\\d{4}-\\d{2}-\\d{2}) (\\d{1,2}):(\\d{2})$", RegexOption.IGNORE_CASE)

internal fun onceAt(schedule: String): Long? = ONCE.find(schedule)?.destructured?.let { (day, hour, minute) ->
    runCatching { atHour(LocalDate.parse(day), hour.toInt(), minute.toInt()) }.getOrNull()
}

// A one-off that will not run again. The hub turns it off after its run; one with no schedule (a Slack command) runs
// only when it is made. A quiet run is not kept, so a passed time counts too.
fun isFinished(j: Row, own: List<Row>, now: Long): Boolean {
    val running = own.firstOrNull()?.str("status") == "running"
    if (isEnabled(j) || j.long("next_run_at") != null || running) return false
    val schedule = j.str("schedule")?.trim().orEmpty()
    return if (schedule.isEmpty()) own.isNotEmpty() else onceAt(schedule)?.let { it <= now } == true
}

private fun endedAt(j: Row, own: List<Row>) =
    own.firstOrNull()?.long("started_at") ?: onceAt(j.str("schedule")?.trim().orEmpty()) ?: 0L

private fun failed(own: List<Row>) = own.firstOrNull()?.str("status") == "error"

// A one-off that failed is not folded for a day, or its failure would pass unseen.
private fun isFolded(j: Row, own: List<Row>, now: Long): Boolean {
    val run = own.firstOrNull()
    if (isFinished(j, own, now)) return !failed(own) || now - (run?.long("finished_at") ?: 0L) > FAILED_JOB_MS
    return !isEnabled(j) && j.long("next_run_at") == null && run?.str("status") != "running"
}

// Routines by name with the failed ones first, the timers of open chats by their next run, and the folded ones: those
// that are off, then the finished one-offs with the newest first.
fun routineGroups(
    jobs: List<Row>,
    runs: Map<Pair<String, String?>, List<Row>>,
    crons: List<ChatCron>,
    chats: List<OpenChat>,
    now: Long
): RoutineGroups {
    val (folded, routines) = jobs.partition { isFolded(it, runs.of(it), now) }
    val (finished, off) = folded.partition { isFinished(it, runs.of(it), now) }
    val byId = chats.associateBy { it.id }
    return RoutineGroups(
        routines.sortedByDescending { jobState(it, runs.of(it), now) == JobState.Failed },
        crons.mapNotNull { c -> byId[c.chat]?.let { ChatTimer(it, c) } }
            .sortedWith(compareBy({ it.cron.next ?: Long.MAX_VALUE }, { it.chat.title.lowercase() })),
        off + finished.sortedByDescending { endedAt(it, runs.of(it)) }
    )
}

private const val MINUTES = 60

// "in 20 min", or when.
fun timerTime(c: ChatCron, now: Long): String? {
    val min = ((c.next ?: return null) - now + MINUTE_MS - 1) / MINUTE_MS
    return if (min <= 0) "now" else if (min < MINUTES) "in $min min" else nextText(c.next, now)
}

// What a routine's row says: why it failed or when it runs, with the folder it works in, and its next run.
fun routineEnds(j: Row, own: List<Row>, paused: List<SyncPaused>, now: Long): Pair<String, String?> {
    val place = repoLabel(j.str("repo"))?.let { ", in $it" }.orEmpty()
    val words = describeSchedule(j.str("schedule")) + place
    val next = j.long("next_run_at")?.takeIf { it > now && isEnabled(j) && hasPrompt(j) }?.let { nextText(it, now) }
    val said = when (jobState(j, own, now)) {
        JobState.Running -> "Running now"
        JobState.Queued -> heldUntil(j, paused, now)?.let { "Usage limit until ${clock(it)}" } ?: "Starts soon"
        JobState.Failed -> runTitle(own.first()).takeIf { isEnabled(j) }
        else -> NO_PROMPT.takeIf { isEnabled(j) && !hasPrompt(j) }
    }
    return (said ?: words) to next
}

// The result of a run on one line.
fun runTitle(r: Row): String {
    val line = firstLine(r.str("output"))
    val ok = r.str("status") == "ok"
    return when {
        r.str("status") == "running" -> "Running"
        ok && line.startsWith("NOTHING NEW", ignoreCase = true) -> "Nothing new"
        line.isNotEmpty() -> line
        else -> if (ok) "Done, without a reply" else "Stopped without a reason"
    }
}

fun usesLine(j: Row, servers: List<String>): String {
    val labels = toolLabels(j.str("tools").orEmpty(), servers).map { if (it == "Chrome") "the browser" else it }
    return (listOf("Tasks") + labels).joinToString(", ")
}

fun usesBrowser(tools: String?) = "browser" in toolIds(tools.orEmpty())
