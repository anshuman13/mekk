package no.pradhan.agentview.nativeapp.app

import io.github.anshuman13.tilework.plural
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import no.pradhan.agentview.nativeapp.app.hub.permission
import no.pradhan.agentview.nativeapp.app.hub.send
import no.pradhan.agentview.nativeapp.app.push.sameAddress
import no.pradhan.agentview.nativeapp.app.waiting.Answered
import no.pradhan.agentview.nativeapp.app.waiting.howAnswered
import no.pradhan.agentview.nativeapp.chat.composer.FileEdit
import no.pradhan.agentview.nativeapp.chat.composer.editFiles
import no.pradhan.agentview.nativeapp.chat.transcript.editPairs
import no.pradhan.agentview.nativeapp.chat.transcript.s
import no.pradhan.agentview.nativeapp.net.Pending
import no.pradhan.agentview.nativeapp.net.answerCmd
import no.pradhan.agentview.nativeapp.net.interruptCmd
import no.pradhan.agentview.nativeapp.net.permissionCmd
import no.pradhan.agentview.nativeapp.net.promptCmd
import no.pradhan.agentview.nativeapp.net.sendFailure
import no.pradhan.agentview.nativeapp.ui.DiffLine
import no.pradhan.agentview.nativeapp.ui.lineDiff
import java.io.IOException
import java.util.UUID

object NoticeOp {
    const val ALLOW = "no.pradhan.agentview.native.ALLOW"
    const val DENY = "no.pradhan.agentview.native.DENY"
    const val REPLY = "no.pradhan.agentview.native.REPLY"
    const val STOP = "no.pradhan.agentview.native.STOP"

    // What the chat should do instead, after Deny.
    const val WORDS = "no.pradhan.agentview.native.WORDS"
    const val ANSWER = "no.pradhan.agentview.native.ANSWER"
    const val CALL = "no.pradhan.agentview.native.CALL"
    const val BUILD = "no.pradhan.agentview.native.BUILD"

    // No button of a notification: a stop of Mordin's Slack replies, kept like an answer while its Mac is away.
    const val STOP_REPLIES = "no.pradhan.agentview.native.STOP_REPLIES"

    // Of an answer whose Mac is away: the next try is due, Retry, and Take it back.
    const val KEPT_DUE = "no.pradhan.agentview.native.KEPT_DUE"
    const val KEPT_RETRY = "no.pradhan.agentview.native.KEPT_RETRY"
    const val KEPT_BACK = "no.pradhan.agentview.native.KEPT_BACK"

    // A note about a waiting chat is over.
    const val NIGHT = "no.pradhan.agentview.native.NIGHT"
    const val PLACES = "no.pradhan.agentview.native.PLACES"

    // You swiped one of the two notifications about waiting chats away.
    const val SWIPED = "no.pradhan.agentview.native.SWIPED"
}

// The server calls a notification action makes: read a chat's open requests and send it a command.
interface NoticeRemote {
    suspend fun pending(chat: String): List<Pending>
    suspend fun send(chat: String, body: String)

    // How a request that is gone ended, as JSON.
    suspend fun answered(id: String): String = "null"
}

sealed interface ActionResult {
    data object Sent : ActionResult
    data object ReadOnly : ActionResult

    // The request was gone already. how: null when nobody knows.
    data class Late(val how: Answered? = null) : ActionResult

    // away: it never reached the server, so it can be sent again.
    data class Failed(val text: String, val away: Boolean = false) : ActionResult
}

internal fun notSent(e: Exception) = ActionResult.Failed("Not sent: ${sendFailure(e).text}", away = e is IOException)

private fun Pending.permission() = (this as? Pending.Permission)?.takeIf { it.toolName != "ExitPlanMode" }

// The one single-select question of a request, which a notification can answer.
private fun Pending.pick() = (this as? Pending.Question)?.questions?.singleOrNull()?.takeIf {
    !it.multiSelect && it.options.isNotEmpty()
}

private const val PREVIEW_WIDTH = 100

// The rows an open notification has, and about the characters in one; a longer line wraps, and wide letters take two
// places.
class Room(val rows: Int = 8, val width: Int = 40)
private const val OPEN_ROWS = 9
internal const val PLAN_READY = "The plan is ready to read"
private val ONE_FILE_MARKS = setOf("New", "Deleted")

private const val WIDE_FROM = '\u2E80'
internal const val OPEN_FOR_ALL = "Open to see all of it"

// What a permission asks for, under its question in the notification: `title` says what it does, empty for a command,
// and `detail` is all of it. `complete`: nothing is cut, missing or unreadable.
class AskPreview(val title: String, val detail: String, val complete: Boolean) {
    val text get() = "$title\n$detail".trim('\n')
}

// shared/chat/askPreview.ts is the same for the Mac; shared/fixtures/ask-preview.json holds the cases of both.
fun askPreview(p: Pending.Permission, room: Room = Room()) = editPreview(p, room) ?: when (p.toolName) {
    "Bash" -> mainInput(p, "", "command", room)
    "WebFetch" -> mainInput(p, "Open a web page", "url", room)
    "WebSearch" -> mainInput(p, "Search the web", "query", room)
    else -> {
        val known = p.toolName.isNotBlank() && p.input.keys.any { inputText(p.input, it).isNotBlank() }
        textPreview(p.toolName, p.input.keys.map { inputLine(p.input, it) }, known, room)
    }
}

// What the agent says about its own request, and how long it may take: not part of what is allowed.
private val SAID_BESIDE = setOf("description", "prompt", "timeout")

private fun mainInput(p: Pending.Permission, title: String, key: String, room: Room): AskPreview {
    val main = p.input.s(key).trim('\n')
    val others = p.input.keys - SAID_BESIDE - key
    return textPreview(title, listOf(main) + others.map { inputLine(p.input, it) }, main.isNotBlank(), room)
}

private fun inputText(input: JsonObject, key: String): String {
    val v = input.getValue(key)
    return if (v is JsonPrimitive && v.isString) v.content else v.toString()
}

private fun inputLine(input: JsonObject, key: String) = "$key: ${inputText(input, key)}".trimEnd()

private fun textPreview(title: String, parts: List<String>, known: Boolean, room: Room): AskPreview {
    val lines = parts.filter { it.isNotBlank() }.flatMap { it.lines() }
    val left = room.rows - if (title.isEmpty()) 0 else rows(title, room.width)
    val complete = known && fits(lines, Room(left, room.width)) && !hides(title)
    val shown = if (complete) lines else cutLines(lines, Room(left - 1, room.width)) + OPEN_FOR_ALL
    return AskPreview(title, shown.joinToString("\n"), complete)
}

// The lines that fit, the last of them cut where the room ends.
private fun cutLines(lines: List<String>, of: Room): List<String> {
    var room = of.rows
    return lines.mapNotNull { line ->
        val left = room
        room -= rows(line, of.width)
        when {
            left <= 0 -> null
            room >= 0 -> line
            else -> {
                var used = 0
                line.takeWhile { c -> (used + width(c) < left * of.width).also { used += width(c) } } + "…"
            }
        }
    }
}

// An edit request: every file by name, then the changed lines that still fit. Null for any other tool.
fun editPreview(p: Pending.Permission, room: Room = Room()): AskPreview? {
    if (editPairs(p.toolName, p.input) == null) return null
    val edits = editFiles(p.toolName, p.input)
    val changed = edits.flatMap { e -> lineDiff(e.old, e.new).filter { it.mark != ' ' } }
    val counts = "+${changed.count { it.mark == '+' }} -${changed.count { it.mark == '-' }}"
    val names = shortNames(edits)
    val one = oneName(edits) ?: p.input.s("file_path").substringAfterLast('/')
    val title = if (names.size > 1) "Change ${names.size} files $counts" else "${p.toolName} $one $counts"

    val listed = if (names.size > 1 || edits.any { it.to.isNotEmpty() }) names else emptyList()
    val all = listed + changed.map { it.mark + it.text }
    // The title takes one row.
    val left = Room(room.rows - 1, room.width)
    val lines = editLines(listed, changed, left)
    val named = listed.isNotEmpty() || fits(listOf(title), Room(1, room.width))
    val complete = named && readable(p, edits) && lines == all && fits(all, left)
    val detail = lines.joinToString("\n").ifEmpty { if (complete) "" else OPEN_FOR_ALL }
    return AskPreview(title, detail, complete)
}

// The name in the title of a request for one file; where it moves stands in the text.
private fun oneName(edits: List<FileEdit>): String? = perFile(edits).firstOrNull()?.let {
    val mark = if (it.mark in ONE_FILE_MARKS) it.mark else ""
    it.copy(path = it.path.substringAfterLast('/'), mark = mark, to = "").title
}

// Several edits of one file as one, which says "every match" when one of them does.
private fun perFile(edits: List<FileEdit>) =
    edits.groupBy { Triple(it.path, it.mark, it.to) }.values.map { same -> same[0].copy(all = same.any { it.all }) }

private fun editLines(names: List<String>, changed: List<DiffLine>, room: Room): List<String> {
    val left = room.rows - names.sumOf { rows(it, room.width) }
    if (left >= 0) return names + changed.take(left).map { it.mark + it.text.take(PREVIEW_WIDTH) }
    var used = 0
    val shown = names.takeWhile { name ->
        val takes = rows(name, room.width)
        (used + takes < room.rows).also { used += takes }
    }
    return shown + "and ${plural(names.size - shown.size, "more file")}"
}

// Every edit names its file and says what happens to it.
private fun readable(p: Pending.Permission, edits: List<FileEdit>): Boolean {
    val asked = if (p.toolName == "MultiEdit") (p.input["edits"] as? JsonArray)?.size else 1
    return edits.isNotEmpty() && edits.size == asked &&
        edits.all { it.path.isNotBlank() && (it.mark.isNotEmpty() || it.old != it.new) }
}

private fun fits(lines: List<String>, room: Room) =
    lines.sumOf { rows(it, room.width) } <= room.rows && lines.none(::hides)

// Characters that can hide or reorder the text around them.
private val HIDING = setOf(
    Character.CONTROL,
    Character.FORMAT,
    Character.LINE_SEPARATOR,
    Character.PARAGRAPH_SEPARATOR
)

private fun hides(line: String) =
    line.codePoints().anyMatch { it != '\t'.code && Character.getType(it).toByte() in HIDING }

private fun width(c: Char) = if (c >= WIDE_FROM) 2 else 1

private fun rows(line: String, wide: Int) = maxOf(1, (line.sumOf(::width) + wide - 1) / wide)

// Each file once, without the folders they all share, so files with the same name can be told apart.
private fun shortNames(edits: List<FileEdit>): List<String> {
    val folders = edits.flatMap { listOf(it.path, it.to) }.filter { it.isNotEmpty() }.map { it.split('/').dropLast(1) }
    val shared = folders.reduceOrNull { a, b -> a.zip(b).takeWhile { (x, y) -> x == y }.map { it.first } }.orEmpty()
    fun short(path: String) = path.split('/').drop(shared.size).joinToString("/")
    return perFile(edits).map { it.copy(path = short(it.path), to = short(it.to)).title }
}

// Reads the whole of a request that is cut in the live list. When that fails it stays cut.
suspend fun noticeAsk(remote: NoticeRemote, n: Notice, shown: Pending): Notice {
    val open = runCatching { remote.pending(n.chatId) }.getOrNull().orEmpty()
    return asked(n, listOf(open.firstOrNull { it.id == shown.id } ?: shown))
}

// The notice with what the oldest open request asks, as in the chat. The body of `n` is the chat's title.
fun asked(n: Notice, open: List<Pending>): Notice {
    val oldest = open.firstOrNull { it.until == null } ?: return n
    val permission = oldest.permission()
    val question = (oldest as? Pending.Question)?.questions?.singleOrNull()
    val told = n.copy(requestId = oldest.id)
    return when {
        permission != null -> {
            // The question stands above it in the same notification.
            val preview = askPreview(permission, Room(OPEN_ROWS - rows(permission.title, Room().width)))
            told.copy(
                ask = NoticeAsk.Permission,
                permissionId = permission.id,
                title = permission.title,
                body = preview.title.ifEmpty { preview.detail },
                sub = n.body,
                detail = preview.text,
                allow = preview.complete && !permission.readFirst,
                cut = !preview.complete
            )
        }
        question != null -> {
            val labels = question.options.map { it.label }
            told.copy(
                ask = NoticeAsk.Question,
                questionId = oldest.id,
                body = question.question,
                detail = labels.withIndex().joinToString("\n") { (i, l) -> "${i + 1}. $l" },
                options = labels.takeUnless { question.multiSelect }.orEmpty()
            )
        }
        // Several questions at once are answered in the chat.
        oldest is Pending.Question -> told.copy(body = oldest.questions.firstOrNull()?.question ?: "It has a question")
        else -> told.copy(body = PLAN_READY)
    }
}

internal const val ANSWERED = "Already answered"
private const val OPEN_TO_ANSWER = "Open the chat to answer"

// What a notification action sends, or why it cannot. Without either the request is gone.
private class Command(val body: String?, val why: String = "")

private fun command(op: String, open: List<Pending>, text: String, requestId: String, newId: () -> String): Command {
    val asked = open.firstOrNull { it.id == requestId }
    return when (op) {
        NoticeOp.STOP -> Command(interruptCmd())
        NoticeOp.ALLOW, NoticeOp.DENY -> {
            val permission = asked?.permission()
            val allow = op == NoticeOp.ALLOW
            if (allow && permission?.readFirst == true) {
                Command(null, OPEN_TO_ANSWER)
            } else {
                Command(permission?.let { permissionCmd(it.id, allow) })
            }
        }
        NoticeOp.ANSWER -> {
            val pick = asked?.pick()?.takeIf { p -> p.options.any { it.label == text } }
            Command(pick?.let { answerCmd(requestId, mapOf(it.question to text)) })
        }
        NoticeOp.WORDS -> Command(promptCmd(text, false, newId()))
        NoticeOp.REPLY -> reply(open, asked, text.trim(), requestId, newId)
        else -> Command(null, "Unknown action")
    }
}

// Your own words. The number or the label of an answer stands for that answer.
internal fun wordsFor(labels: List<String>, typed: String): String {
    val said = typed.trim()
    return labels.getOrNull((said.toIntOrNull() ?: 0) - 1)
        ?: labels.firstOrNull { it.equals(said, ignoreCase = true) } ?: said
}

// The text answers the question of the notification, by its number or label too. A finished chat gets it as a prompt.
private fun reply(
    open: List<Pending>,
    asked: Pending?,
    text: String,
    requestId: String,
    newId: () -> String
): Command {
    val question = asked ?: open.firstOrNull { it is Pending.Question }
    val only = (question as? Pending.Question)?.questions?.singleOrNull()
    return when {
        text.isEmpty() -> Command(null, "Nothing to send")
        requestId.isNotEmpty() && asked == null -> Command(null)
        question != null && only != null -> {
            val labels = question.pick()?.options?.map { it.label }.orEmpty()
            Command(answerCmd(question.id, mapOf(only.question to wordsFor(labels, text))))
        }
        open.isNotEmpty() -> Command(null, OPEN_TO_ANSWER)
        else -> Command(promptCmd(text, false, newId()))
    }
}

// The same commands the in-app buttons send: interrupt for Stop, permission for Allow and Deny, answer for a question,
// prompt for a finished chat.
suspend fun runNoticeAction(
    remote: NoticeRemote,
    readOnly: Boolean,
    op: String,
    chat: String,
    text: String = "",
    requestId: String = "",
    newId: () -> String = { UUID.randomUUID().toString() }
): ActionResult {
    if (readOnly) return ActionResult.ReadOnly
    return try {
        val open = if (op == NoticeOp.STOP || op == NoticeOp.WORDS) emptyList() else remote.pending(chat)
        val command = command(op, open, text, requestId, newId)
        when {
            command.body != null -> {
                remote.send(chat, command.body)
                ActionResult.Sent
            }
            command.why.isEmpty() -> ActionResult.Late(remote.howAnswered(requestId))
            else -> ActionResult.Failed(command.why)
        }
    } catch (e: Exception) {
        notSent(e)
    }
}

// A button of one of Mordin's pushes. `hub` is Mordin's own address, the only one that is called.
suspend fun runCall(url: String, hub: String, readOnly: Boolean, post: suspend (String) -> Unit): ActionResult = when {
    readOnly -> ActionResult.ReadOnly
    !sameAddress(url, hub) -> ActionResult.Failed("Not sent: this is not Mordin's address")
    else -> try {
        post(url)
        ActionResult.Sent
    } catch (e: Exception) {
        notSent(e)
    }
}

// Process-wide flags: a notification action respects the read-only launch check like the Hub does, and a push knows
// whether the app is on screen.
object AppState {
    @Volatile var readOnly = false

    @Volatile var foreground = false
}
