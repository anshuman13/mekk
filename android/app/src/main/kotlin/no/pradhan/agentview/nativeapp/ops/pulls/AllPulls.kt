package no.pradhan.agentview.nativeapp.ops.pulls

import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.pullsIn
import no.pradhan.agentview.nativeapp.app.menu.PULLS_ROUTE
import no.pradhan.agentview.nativeapp.folders.folderOf
import no.pradhan.agentview.nativeapp.net.LiveChat
import no.pradhan.agentview.nativeapp.net.attempt

// The open pull requests of a folder, which GitHub is asked for through one of its open chats.
class FolderPulls(val folder: String, val chat: String, val prs: List<PullRequest>)

// One of a folder, with how to open it.
class PullIn(val at: FolderPulls, val pr: PullRequest)

// More folders than this are not asked at once.
private const val MOST_FOLDERS = 8

// The server reads a folder through an open chat, so one without has no pull requests here. The shown chat's folder is
// the first, then the ones used last.
private fun Hub.pullChats(): List<Pair<String, String>> {
    val st = store.state.value
    val ws = workspace.value
    return st.live.filter { !it.archived && it.cwd.isNotEmpty() }
        .sortedWith(compareByDescending<LiveChat> { it.id == st.shownId }.thenByDescending { it.lastActive })
        .map { ws.folderOf(it.cwd) to it.id }.distinctBy { it.first }.take(MOST_FOLDERS)
}

// Of every folder with an open chat. It fails only when none could be read.
internal suspend fun Hub.allPulls(fresh: Boolean): List<FolderPulls> {
    val read = coroutineScope {
        pullChats().map { (folder, chat) ->
            async { attempt { FolderPulls(folder, chat, pullsIn(chat, fresh)) } }
        }.awaitAll()
    }
    val got = read.mapNotNull { it.getOrNull() }
    if (got.isEmpty()) read.firstOrNull()?.exceptionOrNull()?.let { throw it }
    return got
}

// Its page reads through the open chat, so that is the one of its folder.
internal fun Hub.openPull(p: PullIn) {
    if (pageChat != p.at.chat) open(p.at.chat)
    go(Place(PULLS_ROUTE, p.pr.number.toString()))
}

// Yours, with nothing left to wait for.
fun isReady(pr: PullRequest) =
    pr.mine && !pr.draft && pr.checks == "success" && pr.review !in setOf("CHANGES_REQUESTED", "REVIEW_REQUIRED")

// Each pull request is in one group only. What you can merge goes first.
internal fun pullGroups(all: List<FolderPulls>): List<Pair<String, List<PullIn>>> {
    val every = all.flatMap { at -> at.prs.map { PullIn(at, it) } }.sortedByDescending { it.pr.updatedAt }
    val (ready, rest) = every.partition { isReady(it.pr) }
    val group = { prs: List<PullRequest> -> rest.filter { p -> prs.any { it === p.pr } } }
    return listOf("Ready to merge" to ready) + prGroups(rest.map { it.pr }).map { it.title to group(it.prs) }
}
