package no.pradhan.agentview.nativeapp.workspace.changes

import androidx.compose.runtime.getValue
import kotlinx.serialization.Serializable

// shared/protocol.ts ConflictPart, ConflictFile and ConflictState. A part is text, or a place with the lines of both
// sides.
@Serializable
data class ConflictPart(
    val lines: List<String> = emptyList(),
    val at: Int = 1,
    val place: Int? = null,
    val ours: List<String> = emptyList(),
    val theirs: List<String> = emptyList(),
    val pick: String? = null
)

@Serializable
data class ConflictFile(
    val path: String,
    val ours: String = "",
    val theirs: String = "",
    val hash: String = "",
    val parts: List<ConflictPart> = emptyList(),
    // places, whole, edited or odd.
    val kind: String = "",
    val pick: String? = null,
    val gone: String? = null
)

@Serializable
data class ConflictLeft(val path: String, val places: Int = 0, val left: Int = 0)

@Serializable
data class ConflictState(val files: List<ConflictLeft> = emptyList())

// One question of the page: a place of a file, or a file of which one side is kept whole.
data class ClashStep(val path: String, val place: Int)

// A file you solved by hand has nothing to ask.
fun clashSteps(state: ConflictState) = state.files.flatMap { f -> List(f.places) { ClashStep(f.path, it) } }

// What stands around a place, and what was chosen for it.
class ClashPlace(val part: ConflictPart, val before: List<Pair<Int, String>>, val after: List<Pair<Int, String>>)

private const val AROUND = 3

private fun numbered(p: ConflictPart?) = p?.lines.orEmpty().mapIndexed { i, l -> p!!.at + i to l.trimEnd('\r') }

fun ConflictFile.placeAt(n: Int): ClashPlace? {
    val at = parts.indexOfFirst { it.place == n }.takeIf { it >= 0 } ?: return null
    val text = { i: Int -> numbered(parts.getOrNull(i)?.takeIf { it.place == null }) }
    return ClashPlace(parts[at], text(at - 1).takeLast(AROUND), text(at + 1).take(AROUND))
}

fun ConflictFile.pickAt(n: Int) = if (kind == "places") placeAt(n)?.part?.pick else pick
