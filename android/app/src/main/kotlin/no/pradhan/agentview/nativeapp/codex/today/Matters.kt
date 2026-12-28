package no.pradhan.agentview.nativeapp.codex.today

import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import no.pradhan.agentview.nativeapp.codex.Row
import no.pradhan.agentview.nativeapp.codex.needs.NeedLine
import no.pradhan.agentview.nativeapp.codex.overview.taskKey
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.ops.pulls.PullRequest

private const val SENSE = "sense"

// What Mordin found to be one matter, such as a question that a pull request answers (assistant/src/sense/sense.ts).
// split: you took it apart. The Mac has the same rules in sense.rs.
@Serializable
data class Matter(
    val id: String,
    val title: String,
    val why: String = "",
    val keys: List<String> = emptyList(),
    val split: Int? = null
)

@Serializable private data class Kept(val matters: List<Matter> = emptyList())

// One thing, or the things of a matter in the order to do them.
class Block(val matter: Matter?, val things: List<NeedLine>)

private fun kept(row: Row): List<Matter> = runCatching {
    protocolJson.decodeFromString(Kept.serializer(), row.str("rows").orEmpty()).matters
}.getOrDefault(emptyList())

private fun rowsOf(briefs: List<Row>) = briefs.filter { !it.deleted && it.str("kind") == SENSE }

fun mattersOf(briefs: List<Row>) = rowsOf(briefs).flatMap(::kept).filter { it.split == null }

// The row that has the matter, and its lines once you took it apart. Mordin does not put them together again.
fun takenApart(briefs: List<Row>, matter: Matter): Pair<Row, String>? = rowsOf(briefs).firstNotNullOfOrNull { row ->
    val all = kept(row)
    val next = all.map { if (it.id == matter.id) it.copy(split = 1) else it }
    if (next == all) null else row to protocolJson.encodeToString(Kept.serializer(), Kept(next))
}

fun pullKey(p: PullRequest) = "pull:${p.url}"

private fun NeedLine.inMatter() = if (this is NeedLine.Pull) pullKey(pull) else key

// A matter stands where its first thing would. With one thing left it is that thing alone, and one that has none of
// `things` does not show. more: the tasks of today and the pull requests that only show in a matter.
fun blocksOf(things: List<NeedLine>, matters: List<Matter>, more: List<NeedLine>): List<Block> {
    val left = things.associateByTo(LinkedHashMap()) { it.inMatter() }
    val others = more.associateBy { it.inMatter() }
    return things.mapNotNull { thing ->
        val key = thing.inMatter()
        if (key !in left) return@mapNotNull null
        val matter = matters.firstOrNull { key in it.keys }
        val found = matter?.keys.orEmpty().mapNotNull { left.remove(it) ?: others[it] }
        if (matter == null) left.remove(key)
        if (found.size > 1) Block(matter, found) else Block(null, listOf(thing))
    }
}

internal fun taskLine(row: Row) = NeedLine.Task(taskKey(row.key), row)
