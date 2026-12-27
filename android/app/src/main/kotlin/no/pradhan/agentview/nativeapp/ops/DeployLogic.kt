package no.pradhan.agentview.nativeapp.ops

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import no.pradhan.agentview.nativeapp.codex.DAYS_PER_WEEK
import no.pradhan.agentview.nativeapp.codex.MINUTE_MS
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.dayIn
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.daysFrom
import no.pradhan.agentview.nativeapp.codex.tasks.longDate
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.ui.isoMillis

// What Going live reads (the Deploy types of shared/protocol.ts) and says of days, places and deploys. The titles and
// questions come from the server. The desktop's ops/deploy/words.rs says the same, and going-live.json holds both to
// it.
@Serializable data class DeployRecord(
    val id: Long = 0,
    val sha: String = "",
    val branch: String = "",
    val state: String = "",
    val at: String = "",
    // When its last status came: when it was out, for one that worked.
    val changed: String = "",
    val by: String = "",
    val mine: Boolean = false
)

@Serializable enum class StepState(val said: String, val icon: String) {
    @SerialName("done")
    DONE("done", "pass-filled"),

    @SerialName("running")
    RUNNING("running", "loading"),

    @SerialName("todo")
    TODO("to come", "circle-large")
}

@Serializable data class DeployStep(val name: String, val state: StepState = StepState.TODO)

@Serializable data class DeployRunning(
    val title: String = "",
    val at: String = "",
    val by: String = "",
    val mine: Boolean = false,
    val steps: List<DeployStep> = emptyList()
)

@Serializable data class DeployFailed(
    val at: String = "",
    val step: String = "",
    val why: String = "",
    val url: String = "",
    val silent: Boolean = false
)

@Serializable data class DeployEnv(
    val name: String = "",
    val place: String = name,
    // The place inside a sentence.
    val words: String = place,
    val production: Boolean = false,
    val defaultBranchOnly: Boolean = false,
    val deployed: DeployRecord? = null,
    val rollbackTo: DeployRecord? = null,
    val skipped: List<String> = emptyList(),
    val history: List<DeployRecord> = emptyList(),
    val behind: Int? = null,
    val changes: List<DeployChange> = emptyList(),
    val address: String = "",
    val running: DeployRunning? = null,
    val failed: DeployFailed? = null
)

@Serializable data class DeployChange(val title: String = "", val by: String = "", val at: String = "")

@Serializable enum class ChecksState {
    @SerialName("passed")
    PASSED,

    @SerialName("failed")
    FAILED,

    @SerialName("running")
    RUNNING,

    @SerialName("none")
    NONE
}

@Serializable data class DeployChecks(val state: ChecksState = ChecksState.NONE, val text: String = "")

@Serializable enum class LiveAct {
    @SerialName("deploy")
    DEPLOY,

    @SerialName("fix")
    FIX
}

@Serializable data class DeployLive(
    val env: String,
    val title: String = "",
    val checks: DeployChecks = DeployChecks(),
    val act: LiveAct? = null,
    val button: String = ""
)

@Serializable data class DeployVersion(
    val ref: String,
    val sha: String,
    val question: String,
    val detail: String = "",
    val action: String = "Deploy",
    // Customers would get it with checks that did not pass, so Cancel is the safe answer.
    val careful: Boolean = false,
    val checks: String = ""
)

@Serializable data class DeployHead(val sha: String = "", val branch: String = "")

@Serializable data class DeployStatus(
    val apps: List<String> = emptyList(),
    val app: String = "",
    val serviceUrl: String = "",
    val head: DeployHead = DeployHead(),
    val envs: List<DeployEnv> = emptyList(),
    val live: DeployLive? = null,
    // When this was read, once GitHub does not answer.
    val asOf: String? = null
) {
    // The production place the page is about.
    val liveEnv get() = live?.let { l -> envs.firstOrNull { it.name == l.env } }

    // Something on it changes by itself.
    val moves get() = envs.any { it.running != null } || live?.checks?.state == ChecksState.RUNNING
}

@Serializable data class DeployBranch(val ref: String, val title: String = ref, val at: String = "")

@Serializable private class Branches(val branches: List<DeployBranch> = emptyList())

fun parseDeploy(body: String): DeployStatus = protocolJson.decodeFromString(DeployStatus.serializer(), body)
fun parseDeployVersion(body: String): DeployVersion =
    protocolJson.decodeFromString(DeployVersion.serializer(), body)
fun parseBranches(body: String): List<DeployBranch> =
    protocolJson.decodeFromString(Branches.serializer(), body).branches

// `sha` and `checks` are what the question showed: the server sends nothing else.
fun deployBody(app: String, env: String, v: DeployVersion) = buildJsonObject {
    put("app", app)
    put("env", env)
    put("ref", v.ref)
    put("sha", v.sha)
    put("checks", v.checks)
}.toString()

fun rollbackBody(app: String, env: String, sha: String) = buildJsonObject {
    put("app", app)
    put("env", env)
    put("sha", sha)
}.toString()

fun fixMainBody(app: String) = buildJsonObject { put("app", app) }.toString()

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

fun failedText(env: DeployEnv, f: DeployFailed, all: List<DeployEnv>, main: String, now: Long): String {
    val at = millis(f.at)?.let { " ${moment(it, now)}" }.orEmpty()
    if (f.silent) return "The deploy service has not answered about the deploy started$at."
    val step = if (f.step.isEmpty()) "" else ", at ${f.step}"
    val why = if (f.why.isEmpty()) "" else ": ${f.why.trimEnd('.')}"
    val still = env.deployed?.let { d ->
        val what = branchOn(env, d, main) ?: "the ${versionOf(env, d, all, main, now)}"
        if (env.production) " Customers still have $what." else " ${env.place} still has $what."
    }
    return "The deploy failed$at$step$why.${still.orEmpty()}"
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
    return s.asOf == null && env.running == null && !isOut(env, s.head.sha) && s.live?.checks?.state in UNSURE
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

fun deployWarning(env: DeployEnv) = when {
    env.production -> "This is a production environment."
    env.defaultBranchOnly -> "Only the default branch deploys here."
    else -> null
}

fun putBackDetail(env: DeployEnv, now: Long) = joined(
    " ",
    "It replaces the version that runs there now.",
    leftOut(env.skipped.map(::isoMillis), now),
    deployWarning(env)
)
