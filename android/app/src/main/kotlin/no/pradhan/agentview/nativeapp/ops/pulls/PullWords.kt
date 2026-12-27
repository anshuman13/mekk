@file:Suppress("MatchingDeclarationName")

package no.pradhan.agentview.nativeapp.ops.pulls

import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import no.pradhan.agentview.nativeapp.net.Finding
import no.pradhan.agentview.nativeapp.ops.dayWord
import no.pradhan.agentview.nativeapp.ui.isoMillis
import no.pradhan.agentview.nativeapp.workspace.DiffRow
import no.pradhan.agentview.nativeapp.workspace.PrFile
import no.pradhan.agentview.nativeapp.workspace.commentPrompt
import java.util.Locale

// What the pages of a pull request send and say. The desktop has the same words in ops/pulls/.

// What a comment is written on.
sealed interface WriteOn {
    val key: String

    data class Line(val path: String, val row: DiffRow) : WriteOn {
        override val key = "${row.side} ${row.no} $path"
    }

    data class Reply(val thread: PullThread) : WriteOn {
        override val key = thread.id
    }

    data class Change(val comment: PullComment) : WriteOn {
        override val key = comment.id
    }
}

// The side and the number that GitHub knows a line by.
val DiffRow.side get() = if (line.mark == '-') PullSide.LEFT else PullSide.RIGHT

// A line that did not change is on both sides.
fun DiffRow.isAt(side: PullSide, line: Int) =
    this.line.mark != '@' && if (side == PullSide.LEFT) old == line else this.line.mark != '-' && no == line

fun commentBody(on: WriteOn, text: String, sha: String, id: String) = body(sha) {
    put("text", text)
    when (on) {
        is WriteOn.Line -> place(id, on.path, on.row.no, on.row.side, on.row.line.text)
        is WriteOn.Reply -> {
            place(id, on.thread.path, on.thread.line, on.thread.side, "")
            put("reply", on.thread.id)
        }
        is WriteOn.Change -> put("id", on.comment.id)
    }
}

private fun JsonObjectBuilder.place(id: String, path: String, line: Int, side: PullSide, quote: String?) {
    put("id", id)
    put("path", path)
    put("line", line)
    put("side", side.name)
    if (quote != null) put("quote", quote)
}

fun findingComment(f: Finding, key: String, quote: String?, sha: String, id: String) = body(sha) {
    put("text", listOfNotNull(f.summary, f.failure?.takeIf { it.isNotBlank() }).joinToString("\n\n"))
    put("finding", key)
    place(id, f.file, f.line, PullSide.RIGHT, quote)
}

private fun body(sha: String, more: JsonObjectBuilder.() -> Unit = {}) = buildJsonObject {
    put("sha", sha)
    more()
}.toString()

fun shaBody(sha: String) = body(sha)
fun idBody(id: String) = buildJsonObject { put("id", id) }.toString()
fun textBody(text: String, sha: String) = body(sha) { put("text", text) }
fun sendBody(event: PullEvent, text: String, sha: String) = body(sha) {
    put("event", event.wire)
    put("text", text)
}

fun markBody(f: PrFile, mark: String, sha: String) = body(sha) {
    put("path", f.path)
    put("hash", f.hash)
    put("as", mark)
}

// What the box of the chat gets for a line, as `line_prompt` on the Mac.
fun linePrompt(number: Int, path: String, row: DiffRow) = "#$number " + commentPrompt(path, row, "")

private fun grouped(n: Int) = String.format(Locale.ENGLISH, "%,d", n)

// How much of a file that is too long shows.
fun cutText(f: PrFile): String? {
    val shown = f.shown ?: return null
    val all = grouped(f.lines ?: 0)
    return if (shown == 0) "None of its $all lines are shown" else "The first ${grouped(shown)} of $all lines are shown"
}

// "Grace, yesterday".
fun by(who: String, at: String, now: Long): String =
    isoMillis(at).takeIf { it > 0 }?.let { "$who, ${dayWord(it, now)}" } ?: who

// "Linus asks for changes".
fun verdict(state: String) = when (state) {
    "APPROVED" -> " approved this"
    "CHANGES_REQUESTED" -> " asks for changes"
    else -> ""
}

fun placeText(path: String, line: Int) = path.substringAfterLast('/') + if (line > 0) ", line $line" else ""

// The lines around one of the new file, without what is over a fold, and that line's own text.
fun around(rows: List<DiffRow>, line: Int): Pair<List<DiffRow>, String>? {
    val at = rows.indexOfFirst { it.isAt(PullSide.RIGHT, line) }.takeIf { it >= 0 } ?: return null
    val near = { r: DiffRow -> r.line.mark != '@' }
    val before = rows.subList(maxOf(0, at - NEAR), at).takeLastWhile(near)
    val after = rows.subList(at, minOf(rows.size, at + NEAR + 1)).takeWhile(near)
    return before + after to rows[at].line.text
}

private const val NEAR = 3
