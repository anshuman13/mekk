package no.pradhan.agentview.nativeapp.ops

import no.pradhan.agentview.nativeapp.codex.DAYS_PER_WEEK
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayIn
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.daysFrom
import no.pradhan.agentview.nativeapp.codex.tasks.longDate
import no.pradhan.agentview.nativeapp.ui.isoMillis

// What Going live says of days, places and deploys. The titles and questions come from the server. The desktop's
// ops/deploy/words.rs says the same, and going-live.json holds both to it.
private const val NO_FILE = " has no deploy app"

// The project of a refusal that says it has no deploy file.
fun withoutDeployFile(error: String) = error.takeIf { NO_FILE in it }?.substringBefore(NO_FILE)

private fun millis(iso: String) = isoMillis(iso).takeIf { it > 0 }

private fun capital(s: String) = s.replaceFirstChar { it.uppercase() }

private fun joined(by: String, vararg parts: String?) = parts.filterNot { it.isNullOrEmpty() }.joinToString(by)

// "today", "yesterday", "Monday" and "6 January".
fun dayWord(at: Long, now: Long): String {
    val ago = daysFrom(now, at)
    return when {
        ago <= 0 -> "today"
        ago == 1L -> "yesterday"
        ago < DAYS_PER_WEEK -> dayIn(at, at, "EEEE")
        else -> longDate(at, now)
    }
}

private val NOT_OUT = setOf("failure", "error")

// The day a version first went out there, also after it was put back.
private fun firstOut(env: DeployEnv, d: DeployRecord): Long? =
    (env.history.filter { it.sha == d.sha && it.state !in NOT_OUT } + d).mapNotNull { millis(it.at) }.minOrNull()

// A branch other than main runs there.
private fun branchOn(env: DeployEnv, d: DeployRecord, main: String) =
    d.branch.takeIf { !env.production && it.isNotEmpty() && it != main }

// "version of 6 January", with the time where another version is of the same day.
private fun versionOf(env: DeployEnv, d: DeployRecord, all: List<DeployEnv>, main: String, now: Long): String {
    val at = firstOut(env, d) ?: return "version of an unknown day"
    val others = all.mapNotNull { e -> e.deployed?.let { e to it } } + listOfNotNull(env.rollbackTo?.let { env to it })
    val versions = others.filter { (e, o) -> o.sha != d.sha && branchOn(e, o, main) == null }
    val sameDay = versions.mapNotNull { (e, o) -> firstOut(e, o) }
        .any { dayStart(it) == dayStart(at) }
    return "version of ${dayWord(at, now)}" + if (sameDay) " ${clock(at)}" else ""
}

private fun since(d: DeployRecord, now: Long) = millis(d.at)?.let { "since ${dayWord(it, now)}" }

private fun sender(by: String, mine: Boolean) = if (mine) "you" else by.ifEmpty { null }

// What runs at a place, for its row.
fun runsAt(env: DeployEnv, all: List<DeployEnv>, main: String, now: Long): String {
    val d = env.deployed ?: return "Nothing runs there yet"
    return branchOn(env, d, main)?.let { joined(", ", it, since(d, now)) } ?: capital(versionOf(env, d, all, main, now))
}

fun takesOnlyMain(env: DeployEnv) = env.production || env.defaultBranchOnly

// The title of a place's own page, and the line under it.
fun placeHead(env: DeployEnv, all: List<DeployEnv>, main: String, now: Long): Pair<String, String> {
    val only = if (takesOnlyMain(env)) "Only $main goes there." else ""
    val d = env.deployed ?: return "Nothing runs on ${env.words} yet" to only
    val sent = sender(d.by, d.mine)?.let { "sent by $it" }.orEmpty()
    return branchOn(env, d, main)?.let { "$it is on ${env.words}" to capital(joined(", ", since(d, now), sent)) }
        ?: ("${env.place} has the ${versionOf(env, d, all, main, now)}" to joined(". ", capital(sent), only))
}

// "at 09:46", "yesterday at 23:50" or "on Monday at 09:47".
private fun moment(at: Long, now: Long) = when (val day = dayWord(at, now)) {
    "today" -> "at ${clock(at)}"
    "yesterday" -> "yesterday at ${clock(at)}"
    else -> "on $day at ${clock(at)}"
}

fun startedText(r: DeployRunning, now: Long): String {
    val by = sender(r.by, r.mine)?.let { "by $it" }
    return joined(" ", "Started", by, millis(r.at)?.let { moment(it, now) }) + ". You can leave this page."
}

// Since when customers have it all.
fun outSince(at: String, now: Long): String? = millis(at)?.let { t ->
    "Since " + dayWord(t, now).let { if (it == "today") clock(t) else it }
}

// What runs there while the newest deploy failed.
private fun stillText(env: DeployEnv, all: List<DeployEnv>, main: String, now: Long) = env.deployed?.let { d ->
    val what = branchOn(env, d, main) ?: "the ${versionOf(env, d, all, main, now)}"
    if (env.production) "Customers still have $what." else "${env.place} still has $what."
}

private fun failedTitle(env: DeployEnv, f: DeployFailed) = when {
    f.silent -> "No word from the deploy to ${env.words}"
    env.failures > 1 -> "The last ${env.failures} deploys to ${env.words} failed"
    else -> "The deploy to ${env.words} failed"
}

// The service said nothing about it.
fun noReason(f: DeployFailed) = f.step.isEmpty() && f.why.isEmpty() && f.lines.isEmpty()

// The title of the page of a place where the newest deploy failed, and what stands under it.
fun failedHead(env: DeployEnv, f: DeployFailed, all: List<DeployEnv>, main: String, now: Long): Pair<String, String> {
    val at = millis(f.at)?.let { moment(it, now) }
    val step = f.step.ifEmpty { null }?.let { "at $it" }
    val how = when {
        f.silent -> joined(" ", "It started", at)
        else -> joined(": ", capital(joined(", ", at, step)), f.why.trimEnd('.'))
    }
    val none = when {
        f.silent -> "The deploy service has not answered since."
        noReason(f) -> "The deploy service gave no reason."
        else -> null
    }
    val said = how.ifEmpty { null }?.let { "$it." }
    return failedTitle(env, f) to joined(" ", said, none, stillText(env, all, main, now))
}

// The same on the first page, where the reason is one press away.
fun failedLine(env: DeployEnv, f: DeployFailed, all: List<DeployEnv>, main: String, now: Long) =
    joined(" ", "${failedTitle(env, f)}.", stillText(env, all, main, now))

// "09:46  App failed", one line for each thing the service said.
fun deployLog(f: DeployFailed) = f.lines.joinToString("\n") { joined("  ", millis(it.at)?.let(::clock), it.text) }

private fun changesThat(n: Int, one: String, more: String) =
    if (n == 1) "This change $one" else "These $n changes $more"

// Who put this version back, and that the changes under it left.
fun takenText(t: DeployTaken, now: Long): String {
    val put = joined(" ", "Put back", sender(t.by, t.mine)?.let { "by $it" }, millis(t.at)?.let { moment(it, now) })
    return if (t.count == 0) "$put." else "$put. ${changesThat(t.count, "was taken back", "were taken back")}."
}

// The changes that leave, for the question before a version is put back.
fun leavingText(env: DeployEnv): String {
    val news = env.leaves?.takeIf { it.count > 0 } ?: return "GitHub cannot say which changes leave."
    val older = news.count - news.changes.size
    val lines = listOf(changesThat(news.count, "leaves", "leave") + ":") + news.changes.map { it.title }
    return (lines + listOfNotNull("And $older older ones".takeIf { older > 0 })).joinToString("\n")
}

// "Ada, today", and "Lin, just now" for what came in this minute.
fun changeLine(c: DeployChange, now: Long): String {
    val day = millis(c.at)?.let { if (now - it in 0 until MINUTE_MS) "just now" else dayWord(it, now) }
    return capital(joined(", ", c.by, day))
}

// "Changed today", for a branch that can go out.
fun changedText(at: String, now: Long) = millis(at)?.let { "Changed ${dayWord(it, now)}" }

// Main is there already.
fun isOut(env: DeployEnv, head: String) = env.behind == 0 || env.deployed?.sha == head

private val UNSURE = setOf(ChecksState.FAILED, ChecksState.RUNNING)

// Production can get what its checks do not vouch for only from the menu.
fun canGoAnyway(s: DeployStatus): Boolean {
    val env = s.liveEnv ?: return false
    return !s.stuck && env.running == null && !isOut(env, s.head.sha) && s.live?.checks?.state in UNSURE
}

// What was read before GitHub stopped answering.
fun asOfText(at: String, now: Long): String {
    val from = millis(at)?.let { t -> dayWord(t, now).let { if (it == "today") clock(t) else "$it at ${clock(t)}" } }
    return "GitHub does not answer." + from?.let { " This is from $it." }.orEmpty()
}

// "Put back 6 January", with the time where the version that runs now is of the same day.
fun putBack(to: Long, runs: Long, now: Long) =
    "Put back ${longDate(to, now)}" + if (dayStart(to) == dayStart(runs)) " ${clock(to)}" else ""

// Null when no earlier version is left.
fun putBackLabel(env: DeployEnv, now: Long): String? {
    val (to, runs) = env.rollbackTo to env.deployed
    return if (to == null || runs == null) null else putBack(isoMillis(to.at), isoMillis(runs.at), now)
}

// Which versions are left out because they were taken back, for the question.
fun leftOut(skipped: List<Long>, now: Long) = when (skipped.size) {
    0 -> ""
    1 -> "The version of ${longDate(skipped[0], now)} was taken back once, so it is left out."
    else -> "${skipped.size} versions were taken back once, so they are left out."
}

fun putBackDetail(env: DeployEnv, now: Long): String {
    val out = leftOut(env.skipped.map(::isoMillis), now)
    return joined("\n\n", leavingText(env), out)
}

// Only main goes there and no version is left to put back.
fun firstVersion(s: DeployStatus, env: DeployEnv) =
    !s.stuck && takesOnlyMain(env) && env.deployed != null && env.rollbackTo == null
