package no.pradhan.agentview.nativeapp.ops

import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.tasks.longDate
import no.pradhan.agentview.nativeapp.ui.isoMillis

// The versions a place had, and what the agent is asked about a deploy that failed or was taken back. The desktop's
// ops/deploy/words.rs says the same, and going-live.json holds both to it.

// What runs at a place in a few words, beside its name.
fun runsShort(env: DeployEnv, main: String, now: Long): String {
    val d = env.deployed ?: return "Nothing yet"
    return branchOn(env, d, main) ?: capital(millis(d.at)?.let { "${dayWord(it, now)} ${clock(it)}" }.orEmpty())
}

// What customers have while main has more.
fun customersHave(env: DeployEnv, all: List<DeployEnv>, main: String, now: Long) =
    env.deployed?.takeIf { env.production }?.let { "Customers have the ${versionOf(env, it, all, main, now)}." }

private val RAN = setOf("success", "inactive")

// What ran at a place, the one of now first. A version that ran twice stands there once.
fun versionsAt(env: DeployEnv, main: String, now: Long): List<DeployVersionRow> {
    val ran = listOfNotNull(env.deployed) + env.history.filter { it.state in RAN } + listOfNotNull(env.rollbackTo)
    return ran.distinctBy { it.sha }.map { d ->
        val at = millis(d.at)?.let { "${dayWord(it, now)}, ${clock(it)}" }.orEmpty()
        val words = branchOn(env, d, main)?.let { joined(", ", it, at) } ?: capital(at)
        val by = capital(sender(d.by, d.mine).orEmpty())
        DeployVersionRow(d.sha, words, by, d.sha == env.deployed?.sha, d.sha == env.rollbackTo?.sha)
    }
}

// What the agent is asked about the newest deploy that failed.
fun failedAsk(env: DeployEnv, f: DeployFailed): String {
    val step = if (f.step.isEmpty()) "" else " at ${f.step}"
    val why = f.why.trimEnd('.').let { if (it.isEmpty()) "" else ": $it" }
    return joined("\n\n", "${failedTitle(env, f)}$step$why. Find out why and repair it.", deployLog(f))
}

// What the agent is asked after a version was put back.
fun takenAsk(env: DeployEnv, t: DeployTaken): String {
    val head = "These changes were taken back from ${env.words}. Find out what went wrong."
    return (listOf(head) + t.changes.map { "- ${it.title}" }).joinToString("\n")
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
