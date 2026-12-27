package no.pradhan.agentview.nativeapp.workspace

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.codexZone
import no.pradhan.agentview.nativeapp.codex.dayIn
import no.pradhan.agentview.nativeapp.codex.daysFrom
import java.time.Instant
import java.time.format.DateTimeFormatter
import java.util.Locale

// What the page Kept copies says of a copy and which button leads.
// shared: kept-copies.json, the desktop's `copy_words.rs`.

@Serializable
enum class CopyKind {
    @SerialName("undo")
    UNDO,

    @SerialName("chat")
    CHAT,

    @SerialName("pull")
    PULL,

    @SerialName("terminal")
    TERMINAL
}

// READY: as the undo left it, so it can come back. CHANGED: with other text since. THERE: the copy's text is in it.
@Serializable
enum class CopyState {
    @SerialName("ready")
    READY,

    @SerialName("changed")
    CHANGED,

    @SerialName("there")
    THERE
}

// shared/protocol.ts KeptCopy.
@Serializable
data class KeptCopy(val id: String, val kind: CopyKind, val title: String, val at: Double, val files: Int = 0)

@Serializable
data class KeptCopies(val copies: List<KeptCopy> = emptyList())

@Serializable
data class CopyFile(
    val path: String,
    val state: CopyState,
    val add: Int = 0,
    val del: Int = 0,
    val binary: Boolean = false
)

// shared/protocol.ts KeptCopyPage. `where` is the chat or folder its files go back to, when that is not this one, and
// `lost` how many files have text that is only here.
@Serializable
data class CopyPage(
    val kind: CopyKind,
    val title: String,
    val at: Double,
    val until: Double? = null,
    val where: String? = null,
    val lost: Int = 0,
    val files: List<CopyFile> = emptyList()
)

// The file now against the copy.
@Serializable
data class CopyText(val old: String = "", val new: String = "", val binary: Boolean = false)

enum class CopyDoes { BACK, COMPARE, REMOVE }

data class CopyPress(val label: String, val does: CopyDoes)

data class CopyHead(
    val title: String,
    val under: String,
    val main: CopyPress? = null,
    val second: CopyPress? = null
)

private const val HAND_MADE = "Made in a terminal"
const val BOTH_TEXTS = "Red is what you have now, green is the copy."
const val COPY_GONE = "That copy is gone"

private const val WEEK = 7
private val WEEKDAY = DateTimeFormatter.ofPattern("EEEE", Locale.ENGLISH)
private val NUMBERS = listOf("two", "three", "four", "five", "six", "seven", "eight", "nine")

// "today", "yesterday", "Monday" in the last week, "6 January" or "6 January 2025", for inside a sentence.
private fun dayName(at: Long, now: Long) = when (-daysFrom(at, now)) {
    0L -> "today"
    1L -> "yesterday"
    in 2 until WEEK -> WEEKDAY.format(Instant.ofEpochMilli(at).atZone(codexZone))
    else -> dayIn(at, now, "d MMMM")
}

private fun onDay(at: Double, now: Long) =
    dayName(at.toLong(), now).let { if (it == "today" || it == "yesterday") it else "on $it" }

private fun number(n: Int) = NUMBERS.getOrNull(n - 2) ?: "$n"
private fun String.capital() = replaceFirstChar { it.uppercase() }
private fun nameOf(path: String) = path.substringAfterLast('/')

// The line under a copy in the list.
fun copyLine(copy: KeptCopy, now: Long): String {
    val day = dayName(copy.at.toLong(), now)
    return when {
        copy.kind == CopyKind.TERMINAL && copy.title != HAND_MADE -> "$HAND_MADE, $day"
        day == "today" -> "Today, ${clock(copy.at.toLong())}"
        else -> day.capital()
    }
}

// The end of a file's line. `mine`: you kept your own text.
fun copyEnd(f: CopyFile, mine: Boolean) = when {
    mine -> "Yours stays"
    f.state == CopyState.CHANGED -> "Changed since"
    f.binary -> ""
    else -> listOfNotNull("+${f.add}".takeIf { f.add > 0 }, "−${f.del}".takeIf { f.del > 0 }).joinToString(" ")
}

private fun came(copy: CopyPage, now: Long): String {
    val day = onDay(copy.at, now)
    val said = when (copy.kind) {
        CopyKind.UNDO, CopyKind.CHAT -> "Undone $day."
        CopyKind.PULL -> "Your changes from before the pull $day."
        CopyKind.TERMINAL -> "$HAND_MADE $day. It stays until you remove it."
    }
    val goes = copy.until?.let { "Goes ${onDay(it, now)}." }
    val back = copy.where?.let {
        "${if (copy.files.size == 1) "It goes" else "They go"} back into the folder of $it."
    }
    return listOfNotNull(said, goes, back).joinToString(" ")
}

private fun CopyPage.paths(state: CopyState) = files.filter { it.state == state }.map { it.path }

// The files Bring back takes: never one that has other text since.
fun copySends(copy: CopyPage) = copy.paths(CopyState.READY)

// The files with other text that you have not kept yours of.
fun unsettled(copy: CopyPage, mine: Collection<String>) = copy.paths(CopyState.CHANGED).filter { it !in mine }

private fun namedOr(files: List<String>) = files.singleOrNull()?.let(::nameOf) ?: "${files.size} files"

private fun whoCanCome(ready: List<String>, changed: Int, all: Int) = when {
    ready.isEmpty() -> "Read both texts${if (changed == 1) "" else " of each"} and choose one."
    ready.size == 1 -> "${nameOf(ready[0])} can come back now."
    ready.size + changed == all -> "The ${number(ready.size)} others can come back now."
    else -> "${number(ready.size).capital()} others can come back now."
}

// The title of an open copy, its line and its buttons.
fun copyHead(copy: CopyPage, mine: Collection<String>, now: Long): CopyHead {
    val ready = copySends(copy)
    val there = copy.paths(CopyState.THERE)
    val changed = unsettled(copy, mine)
    val from = onDay(copy.at, now).removePrefix("on ")
    val also = if (there.isEmpty()) "" else " The text of ${namedOr(there)} is already there."
    val back = if (ready.isEmpty()) null else CopyPress("Bring back ${namedOr(ready)}", CopyDoes.BACK)
    val compare = changed.firstOrNull()?.let { CopyPress("Compare ${nameOf(it)}", CopyDoes.COMPARE) }
    return when {
        compare != null -> CopyHead(
            "${namedOr(changed)} ${if (changed.size == 1) "has" else "have"} changed since",
            whoCanCome(ready, changed.size, copy.files.size),
            back ?: compare,
            compare.takeIf { back != null }
        )
        there.size == copy.files.size && copy.lost == 0 -> CopyHead(
            copy.title,
            "From $from. Its text is already in your files.",
            CopyPress("Remove the copy", CopyDoes.REMOVE)
        )
        else -> CopyHead(copy.title, came(copy, now) + also, back)
    }
}

fun removeAsk(lost: Int): Pair<String, String> = "Remove this copy?" to when (lost) {
    0 -> "Its text is already in your files."
    else -> "The text of $lost ${if (lost == 1) "file" else "files"} is not in your project now. It is gone for good."
}

// Nothing is left of the copy once these are back. Git keeps a stash as one piece, so that one stays.
fun isSpent(id: String, copy: CopyPage, back: List<String>) =
    !id.startsWith("stash:") && copy.files.all { it.path in back }
