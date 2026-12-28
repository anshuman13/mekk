package no.pradhan.agentview.nativeapp.codex.meetings.after

import io.github.anshuman13.tilework.Heading
import io.github.anshuman13.tilework.Text
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.serialization.json.add
import no.pradhan.agentview.nativeapp.chat.transcript.s
import no.pradhan.agentview.nativeapp.codex.meetings.SENTENCE

// The words of a summary as they show, with the sentences to press.

// The sentences and lines that show before the fold.
private const val SUMMARY_LINES = 8

enum class BlockKind { Heading, Bullet, Text }

// text has no marks. bold and sentences are ranges of it.
class SummaryBlock(val kind: BlockKind, val text: String, val bold: List<IntRange>, val sentences: List<IntRange>)

private val BULLET = Regex("^([-*\u2022]|\\d+[.)])\\s+")
private val HEADING = Regex("^#+\\s+")

// Takes the stars out. What stood between two pairs of them is bold.
private fun unstarred(line: String): Pair<String, List<IntRange>> {
    val out = StringBuilder()
    val bold = mutableListOf<IntRange>()
    val pieces = line.split("**")
    pieces.forEachIndexed { i, piece ->
        val from = out.length
        out.append(piece.replace("*", ""))
        if (i % 2 == 1 && i < pieces.lastIndex && out.length > from) bold.add(from until out.length)
    }
    return out.toString() to bold
}

private fun sentenceRanges(text: String): List<IntRange> {
    var at = 0
    return text.split(SENTENCE).map { it.trim() }.filter { it.isNotEmpty() }.map { s ->
        val from = text.indexOf(s, at)
        at = from + s.length
        from until at
    }
}

fun summaryBlocks(summary: String): List<SummaryBlock> = summary.lines().map { it.trim() }.mapNotNull { line ->
    val kind = when {
        HEADING.containsMatchIn(line) -> BlockKind.Heading
        BULLET.containsMatchIn(line) -> BlockKind.Bullet
        else -> BlockKind.Text
    }
    val (text, bold) = unstarred(line.replace(HEADING, "").replace(BULLET, "").trim())
    val sentences = if (kind == BlockKind.Heading) emptyList() else sentenceRanges(text)
    SummaryBlock(kind, text, bold, sentences).takeIf { text.isNotBlank() }
}

// How many blocks show before the fold: those with the first eight sentences. null when all of them do.
fun foldAt(blocks: List<SummaryBlock>): Int? {
    var n = 0
    val at = blocks.indexOfFirst { b ->
        n += maxOf(1, b.sentences.size)
        n > SUMMARY_LINES
    }
    return at.takeIf { it >= 0 }?.coerceAtLeast(1)?.takeIf { it < blocks.size }
}
