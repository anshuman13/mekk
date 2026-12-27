package no.pradhan.agentview.nativeapp.ops.pulls

import io.github.anshuman13.tilework.DotState
import io.github.anshuman13.tilework.Status
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.sessions.metaLine
import no.pradhan.agentview.nativeapp.workspace.PrFile

// shared/protocol.ts PullRequest, PullRequestDetail and what they hold.
@Serializable
data class PullRequest(
    val number: Int,
    val title: String = "",
    val author: String = "",
    val branch: String = "",
    val draft: Boolean = false,
    val review: String = "",
    val checks: String = "none",
    val updatedAt: String = "",
    val url: String = "",
    val sha: String = "",
    val additions: Int = 0,
    val deletions: Int = 0,
    val mine: Boolean = false,
    val reviewRequested: Boolean = false,
    // MERGED or CLOSED, null while it is open.
    val state: String? = null,
    // A folder of its project, and the project's name.
    val dir: String = "",
    val project: String = "",
    val group: String = "",
    // What stopped it.
    val why: String? = null,
)

// The pull requests of all projects. error is about those that could not be read.
@Serializable data class PullList(val pulls: List<PullRequest> = emptyList(), val error: String? = null)

fun parsePullList(body: String): PullList = protocolJson.decodeFromString(PullList.serializer(), body)

// The groups of the server in their order: what needs you, then what waits, then what is over.
private val PULL_GROUPS = listOf(
    "review" to "Needs your review",
    "stopped" to "Stopped",
    "ready" to "Ready to merge",
    "waiting" to "Waiting for others",
    "others" to "Between others",
    "done" to "Done",
)
private const val FIRST = 3
private val NEED_YOU = PULL_GROUPS.take(FIRST).map { it.first }

fun pullGroups(all: List<PullRequest>): List<Pair<String, List<PullRequest>>> {
    val by = all.groupBy { it.group }
    return PULL_GROUPS.mapNotNull { (id, name) -> by[id]?.let { name to it } }
}

// The one that needs you most, but not this one.
fun nextPull(all: List<PullRequest>, dir: String, number: Int): PullRequest? {
    val rest = all.filter { it.dir != dir || it.number != number }
    return NEED_YOU.firstNotNullOfOrNull { id -> rest.firstOrNull { it.group == id } }
}

@Serializable data class PrCheck(val name: String, val state: String = "none", val url: String = "")

@Serializable data class PrReview(
    val author: String,
    val state: String = "",
    val body: String = "",
    val at: String = ""
)

@Serializable data class PrCommit(
    val oid: String,
    val message: String = "",
    val author: String = "",
    val at: String = ""
)

@Serializable enum class PullSide { LEFT, RIGHT }

@Serializable data class ThreadComment(
    val author: String = "",
    val text: String = "",
    val at: String = "",
    val mine: Boolean = false
)

// Comments on a line on GitHub. `line` is 0 when the line is no longer in the change.
@Serializable
data class PullThread(
    val id: String,
    val path: String = "",
    val line: Int = 0,
    val side: PullSide = PullSide.RIGHT,
    val solved: Boolean = false,
    val comments: List<ThreadComment> = emptyList(),
)

// What you wrote and did not send yet. where: "checkout.ts, line 13", note: "Not sent yet".
@Serializable
data class PullComment(
    val id: String,
    val path: String = "",
    val line: Int = 0,
    val side: PullSide = PullSide.RIGHT,
    val quote: String = "",
    val text: String = "",
    val reply: String? = null,
    val gone: Boolean = false,
    val where: String = "",
    val note: String = "",
)

@Serializable enum class PullEvent(val wire: String) {
    @SerialName("approve")
    APPROVE("approve"),

    @SerialName("request_changes")
    REQUEST_CHANGES("request_changes"),

    @SerialName("comment")
    COMMENT("comment"),
}

@Serializable enum class PullAct {
    @SerialName("read")
    READ,

    @SerialName("on")
    ON,

    @SerialName("new")
    NEW,

    @SerialName("finish")
    FINISH,

    @SerialName("merge")
    MERGE,
}

@Serializable data class PullButton(val act: PullAct, val label: String)

@Serializable data class NewerPull(val text: String = "")

@Serializable data class PullQuestion(val title: String, val text: String = "")

@Serializable data class PullFailed(val why: String = "", val text: String = "", val event: PullEvent)

@Serializable data class PullSent(val sha: String = "", val event: PullEvent? = null)

@Serializable data class AgentRow(val text: String, val chat: String = "")

@Serializable data class PullRows(
    val checks: String = "",
    val comments: String = "",
    val agent: AgentRow? = null
)

// The question before a merge. stops: something is in the way, so Cancel is the main button.
// way: as picked last for the project.
@Serializable
data class PullMerge(val stops: Boolean = false, val text: String = "", val way: String = "squash")

// Your review, in the words the server writes for both apps (shared/protocol.ts PullReview).
@Serializable
data class PullReview(
    val sha: String = "",
    // When you changed it last, on any device.
    val changed: Long = 0,
    val mine: Boolean = false,
    val line: String = "",
    val button: PullButton? = null,
    val also: PullButton? = null,
    val merge: PullMerge? = null,
    val read: List<String> = emptyList(),
    val opened: List<String> = emptyList(),
    val newer: NewerPull? = null,
    val text: String = "",
    val comments: List<PullComment> = emptyList(),
    val summary: String = "",
    val approve: PullQuestion? = null,
    val failed: PullFailed? = null,
    val sent: PullSent? = null,
    val rows: PullRows = PullRows(),
)

@Serializable
data class PullRequestDetail(
    val sha: String = "",
    val title: String = "",
    val author: String = "",
    val url: String = "",
    val base: String = "",
    val state: String = "",
    val body: String = "",
    val checks: List<PrCheck> = emptyList(),
    val reviews: List<PrReview> = emptyList(),
    val files: List<PrFile> = emptyList(),
    val commits: List<PrCommit> = emptyList(),
    val diff: String = "",
    val threads: List<PullThread> = emptyList(),
    val review: PullReview = PullReview(),
    val branch: String = "",
    val draft: Boolean = false,
    val conflicts: Boolean = false,
    // GitHub merges it once nothing stands in the way.
    val auto: Boolean = false,
    val people: List<PullPerson> = emptyList(),
    val moments: List<PullMoment> = emptyList(),
    val stand: PullStand = PullStand(),
)

// state: waiting, approved, changes or commented, and text says it.
@Serializable data class PullPerson(
    val name: String,
    val you: Boolean = false,
    val state: String = "",
    val text: String = ""
)

@Serializable data class PullMoment(val kind: String = "", val text: String = "", val at: String = "")

// What keeps it from being merged, or that it is over: checks, conflicts, running, review, draft, ready, merged or
// closed.
@Serializable data class PullStand(val step: String = "", val title: String = "")

fun parsePulls(body: String): List<PullRequest> = protocolJson.decodeFromString(
    ListSerializer(PullRequest.serializer()),
    body
)
fun parsePullDetail(body: String): PullRequestDetail = protocolJson.decodeFromString(
    PullRequestDetail.serializer(),
    body
)

fun parsePullReview(body: String): PullReview = protocolJson.decodeFromString(PullReview.serializer(), body)

// What an open page looks for: the newest commit, and when your review changed last.
@Serializable data class PullHead(val sha: String = "", val changed: Long = 0)

fun parsePullHead(body: String): PullHead = protocolJson.decodeFromString(PullHead.serializer(), body)

// The label and tone of a review state; unknown states show nothing.
fun reviewLabel(state: String): Pair<String, Status>? = when (state) {
    "APPROVED" -> "Approved" to Status.Ok
    "CHANGES_REQUESTED" -> "Changes requested" to Status.Warn
    "REVIEW_REQUIRED" -> "Review required" to Status.Warn
    "COMMENTED" -> "Commented" to Status.Neutral
    "DISMISSED" -> "Dismissed" to Status.Neutral
    "PENDING" -> "Pending" to Status.Warn
    else -> null
}

fun checkDot(state: String) = when (state) {
    "success" -> DotState.Ok
    "failure" -> DotState.Bad
    "pending" -> DotState.Busy
    else -> DotState.Faint
}

data class GhProblem(val title: String, val text: String, val cmd: String?, val signIn: Boolean = false)

fun ghProblem(error: String): GhProblem? = when {
    Regex(
        "not installed",
        RegexOption.IGNORE_CASE
    ).containsMatchIn(error) -> GhProblem(
        "GitHub is not connected",
        "Pull requests show here once the GitHub CLI is installed on the Mac.",
        "brew install gh"
    )
    Regex(
        "not logged in",
        RegexOption.IGNORE_CASE
    ).containsMatchIn(
        error
    ) -> GhProblem(
        "GitHub is not connected",
        "The pull requests that wait for you show here once you are signed in.",
        null,
        signIn = true
    )
    Regex(
        "no GitHub remote",
        RegexOption.IGNORE_CASE
    ).containsMatchIn(
        error
    ) -> GhProblem("No GitHub remote", "Open a session in a folder whose repository lives on GitHub.", null)
    else -> null
}

// sha: the commit that was read. The server merges no other.
fun mergeBody(method: String, sha: String) = buildJsonObject {
    put("method", method)
    put("sha", sha)
}.toString()

// What a merge answers: the branch it went into, and whether that can go live from there
// (shared/protocol.ts MergedPull).
@Serializable data class ActedPull(
    val base: String? = null,
    val live: Boolean = false,
    // Its branch is gone on GitHub.
    val removed: Boolean = false,
    // Mekk made its folder, and removes it once the chat there is quiet.
    val folder: Boolean = false
)

fun parseActedPull(body: String): ActedPull = protocolJson.decodeFromString(ActedPull.serializer(), body)

// The folder and prompt of a chat for a pull request (POST /api/gh/pr/:n/fix and /open).
@Serializable data class PullChat(val cwd: String, val text: String)

fun parsePullChat(body: String): PullChat = protocolJson.decodeFromString(PullChat.serializer(), body)

// A way to merge as the server knows it, and in words.
class MergeWay(val id: String, val label: String)

val MERGE_WAYS = listOf(
    MergeWay("squash", "Squash and merge"),
    MergeWay("merge", "Merge commit"),
    MergeWay("rebase", "Rebase and merge"),
)

fun wayOf(id: String?) = MERGE_WAYS.firstOrNull { it.id == id } ?: MERGE_WAYS[0]

fun autoBody(on: Boolean, sha: String, method: String) = buildJsonObject {
    put("on", on)
    put("sha", sha)
    put("method", method)
}.toString()

fun askForBody(name: String) = buildJsonObject { put("name", name) }.toString()
fun rerunBody(url: String) = buildJsonObject { put("url", url) }.toString()
fun replyBody(thread: String, text: String) = buildJsonObject {
    put("thread", thread)
    put("text", text)
}.toString()

fun wayBody(method: String) = buildJsonObject { put("method", method) }.toString()

// GitHub did not merge because somebody has to approve it first.
fun lacksReview(error: String) =
    Regex("approving review|review is required", RegexOption.IGNORE_CASE).containsMatchIn(error)

fun branchPr(prs: List<PullRequest>, branch: String, number: Int? = null) =
    prs.firstOrNull { it.number == number } ?: prs.firstOrNull { branch.isNotEmpty() && it.branch == branch }

fun checksLabel(state: String) = when (state) {
    "success" -> "Checks passed"
    "failure" -> "Checks failed"
    "pending" -> "Checks running"
    else -> null
}

// The PR part of a chat row: "#123" with the review state, and a check dot only when the PR and its checks are known.
data class PrChip(val text: String, val dot: DotState?, val url: String)

// checks is the server's LiveChat.prChecks, used when the repo's PR list is not loaded.
fun prChip(number: Int, pr: PullRequest?, checks: String? = null): PrChip {
    val state = pr?.let { if (it.draft) "Draft" else reviewLabel(it.review)?.first }
    val dot = (pr?.checks ?: checks)?.takeIf { it != "none" }?.let { checkDot(it) }
    return PrChip(metaLine("#$number", state), dot, pr?.url.orEmpty())
}

fun prStripMeta(pr: PullRequest) = listOfNotNull(
    "#${pr.number}",
    "Draft".takeIf {
        pr.draft
    },
    checksLabel(pr.checks),
    reviewLabel(pr.review)?.first
).joinToString(" · ")
