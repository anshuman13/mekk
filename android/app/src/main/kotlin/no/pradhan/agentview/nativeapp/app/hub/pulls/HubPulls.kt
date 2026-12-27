package no.pradhan.agentview.nativeapp.app.hub.pulls

import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.read
import no.pradhan.agentview.nativeapp.net.ApiError
import no.pradhan.agentview.nativeapp.net.READ_ONLY_SENT
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.ops.pulls.ActedPull
import no.pradhan.agentview.nativeapp.ops.pulls.PullChat
import no.pradhan.agentview.nativeapp.ops.pulls.PullHead
import no.pradhan.agentview.nativeapp.ops.pulls.PullList
import no.pradhan.agentview.nativeapp.ops.pulls.PullRequest
import no.pradhan.agentview.nativeapp.ops.pulls.PullRequestDetail
import no.pradhan.agentview.nativeapp.ops.pulls.PullReview
import no.pradhan.agentview.nativeapp.ops.pulls.parseActedPull
import no.pradhan.agentview.nativeapp.ops.pulls.parsePullChat
import no.pradhan.agentview.nativeapp.ops.pulls.parsePullDetail
import no.pradhan.agentview.nativeapp.ops.pulls.parsePullHead
import no.pradhan.agentview.nativeapp.ops.pulls.parsePullList
import no.pradhan.agentview.nativeapp.ops.pulls.parsePullReview
import no.pradhan.agentview.nativeapp.ops.pulls.parsePulls
import no.pradhan.agentview.nativeapp.ui.loadErrorText

private const val PULLS_TTL = 30_000L

suspend fun Hub.pulls(fresh: Boolean): List<PullRequest> {
    val cwd = store.state.value.let { s -> s.session?.cwd ?: s.live.firstOrNull { it.id == s.shownId }?.cwd }
    val c = pullCache
    val now = System.currentTimeMillis()
    val hit = c.list?.takeIf { !fresh && c.cwd == cwd && (it.isActive || now - c.at < PULLS_TTL) }
    val list = hit ?: viewModelScope.async {
        attempt { parsePulls(read("/api/gh/prs" + if (fresh) "?fresh=1" else "")) }
    }.also {
        c.cwd = cwd
        c.at = now
        c.list = it
    }
    return list.await().onFailure { if (c.list === list) c.list = null }.getOrThrow()
}

// Those of every project with an open session, each with where it stands.
suspend fun Hub.pullList(fresh: Boolean): PullList =
    parsePullList(read("/api/gh/pulls" + if (fresh) "?fresh=1" else ""))

@Serializable private data class People(val people: List<String> = emptyList())

// Who can be asked for a review.
suspend fun Hub.pullPeople(): List<String> = protocolJson.decodeFromString<People>(read("/api/gh/people")).people

// Goes to GitHub at once: close, ask-for, say, reply, rerun or auto. It hands over why it did not get there, or null.
fun Hub.doPull(number: Int, act: String, body: String, done: (String?) -> Unit) {
    viewModelScope.launch {
        val got = attempt {
            if (readOnly) throw ApiError(READ_ONLY_SENT)
            api.post("/api/gh/pr/$number/$act", body, pageChat, slow = true)
        }
        done(got.exceptionOrNull()?.let { loadErrorText(it.message.orEmpty()).ifEmpty { "It did not go through" } })
    }
}

// A folder for a session that solves the conflicts. With self the merge is begun there, and you choose the lines.
fun Hub.solvePull(number: Int, self: Boolean, done: (PullChat?) -> Unit) =
    pullChat("/api/gh/pr/$number/solve", """{"self":$self}""", "The branch could not be made ready", done)

suspend fun Hub.pullDetail(number: Int): PullRequestDetail = parsePullDetail(read("/api/gh/pr/$number"))

// The page says why when GitHub refused.
fun Hub.mergePull(number: Int, body: String, done: (Result<ActedPull>) -> Unit) {
    viewModelScope.launch {
        done(
            attempt {
                if (readOnly) throw ApiError(READ_ONLY_SENT)
                parseActedPull(api.post("/api/gh/pr/$number/merge", body, pageChat, slow = true))
            }
        )
    }
}

suspend fun Hub.pullHead(number: Int): PullHead = parsePullHead(read("/api/gh/pr/$number/head"))

// Changes one thing in your review, which the server keeps, or sends it, and hands over the review as it is then. The
// page says why when it did not go through.
fun Hub.keepPull(number: Int, act: String, body: String, done: (Result<PullReview>) -> Unit) {
    viewModelScope.launch {
        val got = attempt {
            if (readOnly) throw ApiError(READ_ONLY_SENT)
            parsePullReview(api.post("/api/gh/pr/$number/$act", body, pageChat, slow = act == "send"))
        }
        done(got)
    }
}

// A chat for the checks that failed and for what reviewers ask for.
fun Hub.fixPull(number: Int, done: (PullChat?) -> Unit) =
    pullChat("/api/gh/pr/$number/fix", "{}", "The session could not be started", done)

fun Hub.openPull(number: Int, done: (PullChat?) -> Unit) =
    pullChat("/api/gh/pr/$number/open", "{}", "Could not open the branch", done)

// Making a folder for the branch can take a minute.
internal fun Hub.pullChat(path: String, body: String, failure: String, done: (PullChat?) -> Unit) {
    var out: PullChat? = null
    writes.run(failure, { out = parsePullChat(api.post(path, body, pageChat, slow = true)) }) { done(out) }
}
