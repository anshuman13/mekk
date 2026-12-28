package no.pradhan.agentview.nativeapp.ops

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import no.pradhan.agentview.nativeapp.net.protocolJson

// What Going live reads and sends: the Deploy types of shared/protocol.ts.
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
    val silent: Boolean = false,
    // What the service said last, oldest first.
    val lines: List<DeployLine> = emptyList()
)

@Serializable data class DeployLine(val at: String = "", val text: String = "")

// How many changes there are, and the newest of them.
@Serializable data class DeployNews(val count: Int = 0, val changes: List<DeployChange> = emptyList())

// An earlier version was put back and still runs: when, by whom, and what went with it.
@Serializable data class DeployTaken(
    val at: String = "",
    val by: String = "",
    val mine: Boolean = false,
    val count: Int = 0,
    val changes: List<DeployChange> = emptyList()
)

// The deploy file has a mistake, so nothing can go out.
@Serializable data class DeployBroken(val says: String = "", val near: String = "", val ask: String = "")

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
    // How many deploys in a row failed after the one that runs now.
    val failures: Int = 0,
    // What Put back takes away; null when GitHub cannot say.
    val leaves: DeployNews? = null,
    val taken: DeployTaken? = null,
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
    val asOf: String? = null,
    val broken: DeployBroken? = null
) {
    // Nothing can be sent from what it says.
    val stuck get() = asOf != null || broken != null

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

// A version that ran at a place. now: it runs there; back: it is the one that can be put back.
data class DeployVersionRow(val sha: String, val at: String, val by: String, val now: Boolean, val back: Boolean)
