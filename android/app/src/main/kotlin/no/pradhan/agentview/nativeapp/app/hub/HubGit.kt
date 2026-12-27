package no.pradhan.agentview.nativeapp.app.hub

import kotlinx.coroutines.flow.map
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import no.pradhan.agentview.nativeapp.net.ApiError
import no.pradhan.agentview.nativeapp.net.READ_ONLY_SENT
import no.pradhan.agentview.nativeapp.net.enc
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.ops.pulls.parsePulls
import no.pradhan.agentview.nativeapp.workspace.ChangesRead
import no.pradhan.agentview.nativeapp.workspace.GitNext
import no.pradhan.agentview.nativeapp.workspace.GitPush
import no.pradhan.agentview.nativeapp.workspace.GitRevFile
import no.pradhan.agentview.nativeapp.workspace.LastCommit
import no.pradhan.agentview.nativeapp.workspace.OpenedPull
import no.pradhan.agentview.nativeapp.workspace.PullText
import no.pradhan.agentview.nativeapp.workspace.PullWords
import no.pradhan.agentview.nativeapp.workspace.changes.ConflictFile
import no.pradhan.agentview.nativeapp.workspace.changes.ConflictState
import no.pradhan.agentview.nativeapp.workspace.changes.GraphPage
import no.pradhan.agentview.nativeapp.workspace.diffPath
import no.pradhan.agentview.nativeapp.workspace.parseBranchDiff
import no.pradhan.agentview.nativeapp.workspace.parseBranchList
import no.pradhan.agentview.nativeapp.workspace.parseCommitDiff
import no.pradhan.agentview.nativeapp.workspace.parseGitStatus

@Serializable
private class PushNow(val push: GitPush? = null)

// What Source control reads and writes in the folder of a chat.
suspend fun Hub.gitStatus() = parseGitStatus(read("/api/git/status"))

suspend fun Hub.gitNext(chat: String = pageChat): GitNext =
    protocolJson.decodeFromString(api.get("/api/git/next", chat))

// How the push goes, which costs the server no run of git.
suspend fun Hub.pushNow(chat: String): GitPush? =
    protocolJson.decodeFromString<PushNow>(api.get("/api/git/push", chat)).push

suspend fun Hub.changes() = ChangesRead(gitNext(), gitStatus())
suspend fun Hub.branchDiff(
    base: String? = null,
    hideWs: Boolean = false,
    scope: String? = null
) = parseBranchDiff(read(diffPath("branch", mapOf("base" to base, "scope" to scope), hideWs)))
suspend fun Hub.branches() = parseBranchList(read("/api/git/branches"))
suspend fun Hub.commitDiff(
    hash: String,
    hideWs: Boolean = false
) = parseCommitDiff(read(diffPath("show", mapOf("hash" to hash), hideWs)))
fun Hub.git(
    action: String,
    body: String,
    failure: String,
    done: (Boolean) -> Unit
) = write("/api/git/$action", body, failure, done)

// The file as it is staged.
suspend fun Hub.stagedFile(path: String): GitRevFile =
    protocolJson.decodeFromString(read("/api/git/file?rev=INDEX&path=${enc(path)}"))

suspend fun Hub.commitDetails(hash: String): LastCommit =
    protocolJson.decodeFromString(read("/api/git/details?hash=${enc(hash)}"))

// A git write that can take minutes, as a hook, the network or the writing of a message does.
suspend fun Hub.slowGit(chat: String, action: String, body: String = "{}") =
    api.post("/api/git/$action", body, chat, slow = true)

// The title and the text the server writes from the chat for a pull request.
suspend fun Hub.pullText(chat: String): PullText =
    protocolJson.decodeFromString(api.get("/api/git/pull-text", chat, slow = true))

suspend fun Hub.openNewPull(chat: String, words: PullWords): OpenedPull {
    val body = buildJsonObject {
        put("title", words.title)
        put("body", words.body)
        put("branch", words.branch)
        if (words.reviewers.isNotEmpty()) put("reviewers", JsonArray(words.reviewers.map(::JsonPrimitive)))
    }
    return protocolJson.decodeFromString(slowGit(chat, "open-pull", body.toString()))
}

// Starts a push, which the server runs by itself. With `pull` what others pushed comes in first.
suspend fun Hub.startPush(chat: String, pull: Boolean) =
    api.post("/api/git/push", """{"start":true,"pull":$pull}""", chat)

suspend fun Hub.stopPush(chat: String, id: Long) = api.post("/api/git/output/stop?id=$id", "{}", chat)

// The open pull requests of the folder of this chat.
internal suspend fun Hub.pullsIn(chat: String, fresh: Boolean) =
    parsePulls(api.get("/api/gh/prs" + if (fresh) "?fresh=1" else "", chat))

// The files a merge has stopped on, and one of them with its places.
internal suspend fun Hub.conflicts(chat: String): ConflictState =
    protocolJson.decodeFromString(api.get("/api/git/conflicts", chat))

internal suspend fun Hub.conflict(chat: String, path: String): ConflictFile =
    protocolJson.decodeFromString(api.get("/api/git/conflict?path=${enc(path)}", chat))

// Keeps the choice for one place, or for the whole file without one, and hands over the file as it is then.
internal suspend fun Hub.pickSide(chat: String, file: ConflictFile, place: Int?, side: String): ConflictFile {
    if (readOnly) throw ApiError(READ_ONLY_SENT)
    val body = buildJsonObject {
        put("path", file.path)
        put("hash", file.hash)
        place?.let { put("place", it) }
        put("side", side)
    }
    return protocolJson.decodeFromString(api.post("/api/git/pick-side", body.toString(), chat))
}

// The newest commits of the branch, or of all of them.
internal suspend fun Hub.graph(limit: Int, all: Boolean): GraphPage =
    protocolJson.decodeFromString(read("/api/git/graph?limit=$limit&scope=${if (all) "all" else "current"}"))

internal suspend fun Hub.searchCommits(words: String): GraphPage =
    protocolJson.decodeFromString(read("/api/git/search?q=${enc(words)}"))
