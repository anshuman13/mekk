package no.pradhan.agentview.nativeapp.workspace.changes

import androidx.compose.runtime.getValue
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.map
import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.codex.dayIn
import no.pradhan.agentview.nativeapp.codex.dayStart
import no.pradhan.agentview.nativeapp.codex.daysFrom

// shared/protocol.ts GraphCommit and GraphPage. A search answers with the commits and `more` only.
@Serializable
data class GraphRef(val name: String = "", val kind: String = "")

@Serializable
data class GraphCommit(
    val hash: String,
    val author: String = "",
    val at: Long = 0,
    val subject: String = "",
    val refs: List<GraphRef> = emptyList()
)

@Serializable
data class GraphPage(
    val commits: List<GraphCommit> = emptyList(),
    val origin: String? = null,
    // Those no remote branch has.
    val local: List<String> = emptyList(),
    val more: Boolean = false
)

// The commits by day, with those that are not pushed first.
fun commitDays(page: GraphPage, now: Long): List<Pair<String, List<GraphCommit>>> {
    val here = page.local.toSet()
    val (mine, sent) = page.commits.filter { c -> c.refs.none { it.kind == "stash" } }.partition { it.hash in here }
    val days = sent.groupBy { dayStart(it.at) }.map { (day, list) -> dayName(day, now) to list }
    return listOf("Not pushed" to mine).filter { mine.isNotEmpty() } + days
}

private fun dayName(day: Long, now: Long) = when (daysFrom(day, now)) {
    0L -> "Today"
    -1L -> "Yesterday"
    else -> dayIn(day, now)
}

private val GITHUB_REPO = Regex("github\\.com[:/](.+?)(?:\\.git)?/?$")

fun commitUrl(origin: String?, hash: String) =
    origin?.let { GITHUB_REPO.find(it) }?.let { "https://github.com/${it.groupValues[1]}/commit/$hash" }
