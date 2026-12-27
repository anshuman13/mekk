package no.pradhan.agentview.nativeapp.workspace

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import no.pradhan.agentview.nativeapp.codex.autopilot.GitCommit
import no.pradhan.agentview.nativeapp.net.protocolJson
import no.pradhan.agentview.nativeapp.ui.DiffLine
import no.pradhan.agentview.nativeapp.ui.lineDiff

// shared/protocol.ts GitStatus.
@Serializable
data class GitFile(
    val path: String,
    val status: String = "M",
    val staged: Boolean = false,
    val conflict: Boolean = false
)

// Files outside the chat's folder, named from it (`../a.ts`).
@Serializable
data class GitOutside(val staged: List<String> = emptyList(), val conflicts: List<String> = emptyList())

// How many changes of a file go into a commit, and how many it has.
@Serializable
data class GitPart(@SerialName("in") val goes: Int, val of: Int)

@Serializable
data class GitStatus(
    val branch: String = "",
    val ahead: Int = 0,
    val behind: Int = 0,
    val files: List<GitFile> = emptyList(),
    val hashes: Map<String, String> = emptyMap(),
    val outside: GitOutside = GitOutside(),
    // The files that are staged in part.
    val parts: Map<String, GitPart> = emptyMap()
)

// The files and what comes next, read together.
data class ChangesRead(val next: GitNext, val status: GitStatus)

// A file as a commit has it, or as it is staged.
@Serializable
data class GitRevFile(val exists: Boolean = false, val binary: Boolean = false, val content: String = "")

@Serializable
data class LastCommit(val hash: String, val parents: List<String> = emptyList(), val message: String = "")

// `clash` is there when your own changes did not fit after the pull and are in the stash, and `kept` is their entry.
@Serializable
data class PullReply(val pulled: Int? = null, val clash: String? = null, val kept: String? = null)

fun parseGitStatus(body: String): GitStatus = protocolJson.decodeFromString(GitStatus.serializer(), body)

// Says which files outside the chat's folder a commit takes too. A stopped merge has its own.
// shared: also-commits.json, the desktop's `also_commits`.
fun alsoCommits(staged: List<String>, stopped: Boolean): String? = when {
    stopped || staged.isEmpty() -> null
    staged.size == 1 -> "Also commits ${staged[0]}, staged outside this folder"
    else -> "Also commits ${staged.size} files staged outside this folder"
}

// Names the files in conflict that this chat cannot solve, as the desktop's `outside_text`.
fun outsideText(conflicts: List<String>): String? {
    val first = conflicts.firstOrNull() ?: return null
    val more = conflicts.size - 1
    val (whose, what) = if (more == 0) "$first is" to "it" else "$first and $more more are" to "them"
    return "$whose outside this chat's folder. Solve $what in a chat in the repository's root."
}

// What happened to a file, unless it only changed.
fun stateWord(f: GitFile) = when (f.status) {
    "?", "A" -> "New"
    "D" -> "Deleted"
    "R" -> "Renamed"
    else -> null
}

// `all`: these are all the files that can be undone, which the copy then says.
fun pathsBody(files: List<GitFile>, all: Boolean = false) = buildJsonObject {
    put("paths", JsonArray(files.map { JsonPrimitive(it.path) }))
    if (all) put("all", true)
}.toString()

// What is ticked, for a commit or for the message of one.
fun pickedBody(picked: Picked, amend: Boolean, more: JsonObjectBuilder.() -> Unit = {}) = buildJsonObject {
    put("files", JsonArray(picked.files.map(::JsonPrimitive)))
    put("parts", JsonArray(picked.parts.map(::JsonPrimitive)))
    put("amend", amend)
    more()
}.toString()

fun stagedBody(path: String, content: String) = buildJsonObject {
    put("path", path)
    put("content", content)
}.toString()

// Where the server found a mark of a conflict in what is staged, with its sentence.
data class ConflictMarks(val file: String, val line: Int, val text: String) {
    // The app opens no file outside the chat's folder.
    val opens get() = !file.startsWith("../")
}

private val MARKS = Regex("^(.+) still has the marks of a conflict on line (\\d+)(,.*)?$")

// shared: conflict-marks.json, the desktop's `marks_in`.
fun marksIn(error: String) = MARKS.find(error)?.let {
    ConflictMarks(it.groupValues[1], it.groupValues[2].toInt(), error)
}

// A copy the server kept before an undo, and the files in it.
@Serializable
data class Undone(val id: String, val files: List<String>)

// `undone` is missing when no file changed. `changed` names files with other text by now; then nothing was written.
@Serializable
data class UndoReply(val undone: Undone? = null, val changed: List<String> = emptyList())

private const val NAMED = 3

private fun nameOf(path: String) = path.substringAfterLast('/')

// What a page says after an undo, or after it was brought back, and the button that takes that back.
// shared: undo-text.json, the desktop's `undone_text`.
fun undoneLine(files: List<String>, back: Boolean): Pair<String, String> {
    val one = files.singleOrNull()
    val what = if (one != null) "${nameOf(one)} is" else "${files.size} files are"
    return when {
        back -> "$what back" to "Undo"
        one != null -> "$what as it was" to "Bring it back"
        else -> "$what undone" to "Bring them back"
    }
}

// shared: undo-text.json, the desktop's `undo_all_ask`.
fun undoAllAsk(files: Int, new: Boolean): Pair<String, String> {
    val removes = if (new) ", and new files are removed" else ""
    return "Undo the changes in $files ${if (files == 1) "file" else "files"}?" to
        "They go back to what is staged or committed$removes. A copy is kept for 7 days."
}

// shared: undo-text.json, the desktop's `changed_ask`.
fun changedAsk(files: List<String>): Pair<String, String> {
    val one = files.singleOrNull()
    val title = if (one != null) "${nameOf(one)} has changed since" else "${files.size} files have changed since"
    val more = if (files.size > NAMED) " and ${files.size - NAMED} more" else ""
    val whose = if (one != null) "it has" else "they have"
    return title to "This replaces the text in ${files.take(NAMED).joinToString()}$more. " +
        "A copy of the text $whose now is kept for 7 days."
}

fun fileDiff(original: String, content: String): List<DiffLine> {
    val a = original.split('\n')
    val b = content.split('\n')
    var head = 0
    while (head < a.size && head < b.size && a[head] == b[head]) head++
    var tail = 0
    while (tail < a.size - head && tail < b.size - head && a[a.size - 1 - tail] == b[b.size - 1 - tail]) tail++
    val mid = lineDiff(
        a.subList(head, a.size - tail).joinToString("\n"),
        b.subList(head, b.size - tail).joinToString("\n")
    )
        .let { if (head < a.size - tail || head < b.size - tail) it else emptyList() }
    return a.subList(0, head).map { DiffLine(' ', it) } + mid +
        a.subList(a.size - tail, a.size).map { DiffLine(' ', it) }
}

fun changesOnly(lines: List<DiffLine>, context: Int = 3): List<DiffLine> {
    val near = BooleanArray(lines.size)
    lines.forEachIndexed { i, l ->
        if (l.mark != ' ') for (k in maxOf(0, i - context)..minOf(lines.size - 1, i + context)) near[k] = true
    }
    val out = mutableListOf<DiffLine>()
    var hidden = 0
    lines.forEachIndexed { i, l ->
        if (near[i]) {
            if (hidden > 0) out += DiffLine('@', "$hidden unchanged lines")
            hidden = 0
            out += l
        } else {
            hidden++
        }
    }
    if (hidden > 0) out += DiffLine('@', "$hidden unchanged lines")
    return out
}

// hash, lines and shown are only there in a pull request (shared/protocol.ts PullFile).
@Serializable data class PrFile(
    val path: String,
    val additions: Int = 0,
    val deletions: Int = 0,
    val hash: String? = null,
    val lines: Int? = null,
    val shown: Int? = null
)

fun splitDiff(diff: String): Map<String, String> = diffParts(diff).mapValues { (_, part) ->
    val at = part.indexOf("\n@@")
    if (at >= 0) part.substring(at + 1) else ""
}

// Each file's part of the diff with its header, which also tells two versions of a picture apart.
fun diffParts(diff: String): Map<String, String> {
    val out = LinkedHashMap<String, String>()
    val head = Regex("^diff --git a/.* b/(.*)$", RegexOption.MULTILINE)
    for (part in diff.split(Regex("(?m)^(?=diff --git )"))) {
        val m = head.find(part) ?: continue
        out[m.groupValues[1]] = part
    }
    return out
}

fun patchLines(patch: String): List<DiffLine> = patch.trimEnd('\n').split('\n').map { l ->
    val mark = diffMark(l)
    DiffLine(mark, if (mark == '@' || l.isEmpty()) l else l.substring(1))
}

fun diffMark(line: String) = when {
    line.startsWith("@@") -> '@'
    line.startsWith("+") -> '+'
    line.startsWith("-") -> '-'
    else -> ' '
}

// A diff line with its line number: in the new file for kept and added lines, in the old file for removed ones, 0 for a
// fold. `old` is its number in the old file, 0 for an added line, and known only for the rows of a patch.
data class DiffRow(val line: DiffLine, val no: Int, val old: Int = 0)

private val HUNK = Regex("""^@@ -(\d+)(?:,\d+)? \+(\d+)""")

// One file's patch from its first `@@` on, as splitDiff cuts it, with each line's own numbers. A fold stands between
// two hunks. Cases in shared/fixtures/patch-rows.json; the desktop has the same in diff/rules.rs.
fun patchRows(patch: String): List<DiffRow> {
    var old = 1
    var new = 1
    val out = ArrayList<DiffRow>()
    // "\\ No newline at end of file" is no line.
    val lines = patch.removeSuffix("\n").split('\n').filterNot { it.startsWith('\\') }
    for (l in lines.takeIf { patch.isNotEmpty() }.orEmpty()) {
        val start = HUNK.find(l)
        if (start != null) {
            old = start.groupValues[1].toInt()
            new = start.groupValues[2].toInt()
            if (out.isNotEmpty()) out += DiffRow(DiffLine('@', "\u22ef"), 0)
            continue
        }
        val line = DiffLine(diffMark(l), l.drop(1))
        out += when (line.mark) {
            '-' -> DiffRow(line, old, old++)
            '+' -> DiffRow(line, new++)
            else -> DiffRow(line, new++, old++)
        }
    }
    return out
}

private fun hidden(n: Int) = DiffRow(DiffLine('@', if (n == 1) "1 unchanged line" else "$n unchanged lines"), 0)

// The same with how many lines a patch leaves out, also over its first part.
fun withGaps(rows: List<DiffRow>): List<DiffRow> {
    var last = 0
    val out = ArrayList<DiffRow>(rows.size + 1)
    rows.forEachIndexed { i, r ->
        if (r.line.mark == '@') return@forEachIndexed
        val starts = i == 0 || rows[i - 1].line.mark == '@'
        // A part that begins with a removed line has the number of the new file further down.
        val part = if (starts) {
            rows.subList(
                i,
                rows.size
            ).asSequence().takeWhile { it.line.mark != '@' }
        } else {
            emptySequence()
        }
        val first = part.firstOrNull { it.line.mark != '-' }?.no ?: 0
        if (first - last > 1) out += hidden(first - last - 1)
        out += r
        if (r.line.mark != '-') last = r.no
    }
    return out
}

fun diffRows(lines: List<DiffLine>, onlyChanges: Boolean, context: Int = 3): List<DiffRow> {
    var old = 0
    var new = 0
    val numbered = lines.map { l ->
        DiffRow(
            l,
            when (l.mark) { '-' -> ++old
                '+' -> ++new
                else -> {
                    old++
                    ++new
                } }
        )
    }
    if (!onlyChanges) return numbered
    val folded = changesOnly(lines, context)
    var i = 0
    return folded.map { f ->
        if (f.mark == '@') {
            DiffRow(f, 0)
        } else {
            while (numbered[i].line !== f) i++
            numbered[i++]
        }
    }
}

fun fileDiffLines(original: String, content: String): List<DiffLine> =
    if (original.isEmpty()) {
        content.removeSuffix("\n").split('\n').filter {
            content.isNotEmpty()
        }.map { DiffLine('+', it) }
    } else {
        fileDiff(original, content)
    }

fun blockOf(lines: List<DiffLine>, line: DiffLine): Int {
    var block = -1
    var inBlock = false
    for (l in lines) {
        if (l.mark == ' ') {
            inBlock = false
        } else if (!inBlock) {
            block++
            inBlock = true
        }
        if (l === line) return if (l.mark == ' ') -1 else block
    }
    return -1
}

// The numbers of the changes in a diff.
fun blocks(lines: List<DiffLine>) = oldSpans(lines).indices.toSet()

private const val MOST_QUOTED = 14

// The old and the new lines of a change, with - and + before them.
fun changeText(lines: List<DiffLine>, k: Int): String {
    val own = lines.filter { it.mark != ' ' && blockOf(lines, it) == k }
    val shown = own.take(MOST_QUOTED).map { "${it.mark} ${it.text}" }
    return (shown + listOfNotNull("…".takeIf { own.size > MOST_QUOTED })).joinToString("\n")
}

fun revertBlock(lines: List<DiffLine>, k: Int) = revertBlocks(lines, setOf(k))

// The new text with these changes put back to the old one.
fun revertBlocks(lines: List<DiffLine>, out: Set<Int>): String {
    val text = ArrayList<String>()
    var block = -1
    var inBlock = false
    for (l in lines) {
        if (l.mark == ' ') {
            inBlock = false
            text += l.text
            continue
        }
        if (!inBlock) {
            block++
            inBlock = true
        }
        if (l.mark == (if (block in out) '-' else '+')) text += l.text
    }
    return text.joinToString("\n")
}

// The lines of the old text that each change takes the place of, from the first up to the last.
private fun oldSpans(lines: List<DiffLine>): List<Pair<Int, Int>> {
    val spans = ArrayList<Pair<Int, Int>>()
    var at = 0
    var inBlock = false
    for (l in lines) {
        if (l.mark == ' ') {
            inBlock = false
            at++
            continue
        }
        if (!inBlock) spans += at to at
        inBlock = true
        if (l.mark == '-') spans[spans.lastIndex] = spans.last().first to ++at
    }
    return spans
}

// Which changes of a file go into the commit when it is staged in part. Both are diffs against the last commit.
fun stagedBlocks(lines: List<DiffLine>, staged: List<DiffLine>): Set<Int> {
    val there = oldSpans(staged)
    return oldSpans(lines).withIndex().filter { (_, span) ->
        val (from, to) = span
        there.any { (f, t) -> f == from || (f < to && from < t) }
    }.map { it.index }.toSet()
}

fun commentPrompt(path: String, row: DiffRow, comment: String): String {
    val where = if (row.line.mark == '-') "$path:${row.no} (removed line)" else "$path:${row.no}"
    return "$where\n> ${row.line.text}\n\n${comment.trim()}"
}

fun appendPrompt(draft: String, prompt: String) = if (draft.isBlank()) prompt else draft.trimEnd() + "\n\n" + prompt

// shared: server/src/workspace/git.ts branchDiff, the commits this branch made since the default branch.
@Serializable data class BranchDiff(
    val base: String = "",
    val scope: String = "",
    val files: List<PrFile> = emptyList(),
    val diff: String = "",
    val commits: List<GitCommit> = emptyList()
)

fun parseBranchDiff(body: String): BranchDiff = protocolJson.decodeFromString(BranchDiff.serializer(), body)

// shared: server/src/workspace/git.ts branchList, the local and remote branches the Changes screen can compare against.
@Serializable data class BranchList(val branches: List<String> = emptyList(), val base: String = "")

fun parseBranchList(body: String): BranchList = protocolJson.decodeFromString(BranchList.serializer(), body)

// The picked compare-against branch, kept per folder.
fun compareBaseKey(cwd: String) = "compareBase:$cwd"

// Mark as viewed keeps a row key (s:path or w:path) to the blob it was viewed at.
fun rowKey(f: GitFile) = (if (f.staged) "s:" else "w:") + f.path

fun viewedAfter(saved: Map<String, String>, hashes: Map<String, String>, toggle: String? = null): Map<String, String> {
    val out = saved.filter { (k, h) -> hashes[k] == h && k != toggle }.toMutableMap()
    val h = toggle?.let { hashes[it] }
    if (toggle != null && h != null && saved[toggle] != h) out[toggle] = h
    return out
}

fun viewedKey(cwd: String) = "viewedFiles:$cwd"
private val viewedSerializer = kotlinx.serialization.builtins.MapSerializer(String.serializer(), String.serializer())
fun decodeViewed(s: String?): Map<String, String> = s?.let {
    runCatching { protocolJson.decodeFromString(viewedSerializer, it) }.getOrNull()
} ?: emptyMap()
fun encodeViewed(m: Map<String, String>): String = protocolJson.encodeToString(viewedSerializer, m)

fun parseCommitDiff(body: String): BranchDiff = parseBranchDiff(body)

// On the default branch itself the commits are what origin does not
// have yet.
// The Changes ⋯ menu: unfolded diffs, and ws=0 to hide whitespace-only
// changes.
fun toggledOpen(open: List<String>, path: String) = if (path in open) open - path else open + path
fun diffPath(route: String, params: Map<String, String?>, hideWs: Boolean): String {
    val q = (params + ("ws" to if (hideWs) "0" else null)).filterValues {
        !it.isNullOrEmpty()
    }.map { (k, v) -> "$k=${java.net.URLEncoder.encode(v, "UTF-8").replace("+", "%20")}" }
    return "/api/git/$route" + if (q.isEmpty()) "" else "?" + q.joinToString("&")
}
const val HIDE_WS_KEY = "hideWhitespace"

// All changes is the branch against its base, "uncommitted" the working tree against HEAD.
const val SCOPE_KEY = "diffScope"
const val UNCOMMITTED = "uncommitted"

fun committedLabel(branch: String?, base: String, scope: String = "") = when {
    scope == UNCOMMITTED -> "Uncommitted changes"
    branch == base -> "Not pushed"
    else -> "Committed since $base"
}
