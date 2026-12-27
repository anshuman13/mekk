package no.pradhan.agentview.nativeapp.app

import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.app.waiting.isQuiet
import no.pradhan.agentview.nativeapp.codex.autopilot.STOPPED_BY_YOU
import no.pradhan.agentview.nativeapp.net.ChatRun
import no.pradhan.agentview.nativeapp.net.LiveChat
import no.pradhan.agentview.nativeapp.sessions.waits
import no.pradhan.agentview.nativeapp.ui.UNTITLED
import java.net.URLEncoder

// Each kind is one Android channel and one switch in Settings, in the order they show there. Builds and routines use
// the same three. An id never changes: Android keeps the user's sound and on or off under it.
enum class NoticeKind(val channel: String, val label: String) {
    Approval("approvals", "Needs you"),
    Finished("finished", "Finished"),
    Failed("failed", "Failed"),
}

// The channels builds and routines had for themselves in older versions, each for an end and for a stop that needs you.
val RUN_CHANNELS = setOf("builds", "routines")

// The kinds that stay on when those channels go: a kind with any of its old channels on.
fun kindsOf(channelsOn: Set<String>): Set<NoticeKind> {
    val runs = channelsOn.any { it in RUN_CHANNELS }
    return NoticeKind.entries.filter { it.channel in channelsOn || (runs && it != NoticeKind.Failed) }.toSet()
}

enum class NoticeAsk { None, Permission, Question }

@Serializable
data class Notice(
    val kind: NoticeKind,
    val chatId: String,
    val title: String,
    val body: String,
    val ask: NoticeAsk = NoticeAsk.None,
    val permissionId: String = "",
    val questionId: String = "",
    val detail: String = "",
    val sub: String = "",
    val options: List<String> = emptyList(),
    // Whether the notification shows all of what a permission asks: without that it has no Allow.
    val allow: Boolean = false,
    // `detail` does not hold all of it.
    val cut: Boolean = false,
    // Of a build or a routine: it says it all, so nothing is looked up in the chat and there is no Reply.
    val run: Boolean = false,
    val runId: String = "",
    // The open request, also when it cannot be answered from the notification.
    val requestId: String = "",
    // When it happened or was sent, 0 for now.
    val at: Long = 0,
    // Where a tap goes, the chat when empty.
    val link: String = "",
    // The Mac it came from, by address and by name. The buttons talk only to that one.
    val origin: String = "",
    val mac: String = "",
    // The chat's title.
    val chat: String = "",
    // From Mordin and not about a chat, so opening the app does not clear it.
    val mordin: Boolean = false,
    val calls: List<NoticeCall> = emptyList(),
    // What a build asks; `options` are the labels of its answers.
    val build: BuildQuestion? = null,
    // Names what waits, the same on its Mac. It is shown by app/waiting then.
    val waits: String = "",
    // The request is of the agent of a build's task.
    val ofTask: Boolean = false
)

// A button Mordin gave a push: `opens` shows the address, else it is called.
@Serializable
data class NoticeCall(val label: String, val url: String, val opens: Boolean)

// Android cuts the end of a long line, where the Mac stands.
private const val ABOUT_MAX = 28

// Which chat on which Mac.
fun Notice.about(): String {
    val name = chat.ifEmpty { sub }
    val short = if (name.length > ABOUT_MAX) name.take(ABOUT_MAX - 1).trimEnd() + "…" else name
    return when {
        mac.isEmpty() -> sub
        name.isEmpty() -> mac
        else -> "$short, on $mac"
    }
}

// Two questions of one chat are two notifications, also from two tasks of its build.
fun noticeId(n: Notice): Int {
    val asks = n.requestId + n.build?.task?.toString().orEmpty() + if (n.waits.isEmpty()) "" else n.origin + n.waits
    val about = if (n.chatId.isEmpty()) n.link + n.title else n.chatId + asks
    return (n.kind.channel + about).hashCode()
}

fun repoName(c: LiveChat) = c.cwd.trimEnd('/').substringAfterLast('/')

// Cases in shared/fixtures/chat-notices.json: the notice a chat earns when it ends. What it waits with is in
// app/waiting.
// A muted chat sends nothing. The chat of a run stays silent when it finishes: the run reports.
fun chatNotice(before: LiveChat, c: LiveChat, muted: Boolean): Notice? {
    if (muted || c.quietTurns) return null
    val repo = repoName(c)
    if (c.pending > before.pending) return null
    if (c.failed && !before.failed) return Notice(NoticeKind.Failed, c.id, "Failed in $repo", c.title)
    // The run can be gone from the list in the same change that ends the turn.
    val inRun = before.run != null || c.run != null
    // One that waits for a command goes on when it ends, and finishes then.
    val stopped = before.running && !c.running && !c.failed && c.commands == 0
    if (inRun || !stopped) return null
    val title = "Finished in $repo"
    return if (c.last.isNullOrEmpty()) {
        Notice(
            NoticeKind.Finished,
            c.id,
            title,
            c.title
        )
    } else {
        Notice(NoticeKind.Finished, c.id, title, c.last, sub = c.title)
    }
}

fun notices(was: List<LiveChat>, now: List<LiveChat>, muted: Set<String> = emptySet()): List<Notice> =
    now.mapNotNull { c ->
        val before = was.firstOrNull { it.id == c.id } ?: return@mapNotNull null
        chatNotice(before, c, c.sessionId in muted)?.copy(at = c.lastActive)
    }

private const val RUN_DONE = "done"

private fun runWord(r: ChatRun) = if (r.kind == "job") "Routine" else "Build"

private fun hasEnded(before: ChatRun, r: ChatRun) =
    before.state != RUN_DONE && r.state == RUN_DONE && r.why != STOPPED_BY_YOU

// The notice a build or a routine in a repo earns when it ends.
fun runNotice(before: ChatRun, r: ChatRun, chat: LiveChat?, muted: Boolean): Notice? {
    if (muted || !hasEnded(before, r)) return null
    val title = "${runWord(r)} ended${inRepo(chat?.cwd ?: r.cwd)}"
    val n = Notice(NoticeKind.Finished, r.chatId, title, r.title, run = true, runId = r.id, at = r.endedAt ?: 0)
    return if (r.why.isEmpty()) n else n.copy(body = r.why, sub = r.title)
}

private fun inRepo(cwd: String?): String {
    val repo = cwd.orEmpty().trimEnd('/').substringAfterLast('/')
    return if (repo.isEmpty()) "" else " in $repo"
}

// Before its stop time a build says nothing: the Mac pushes how it stands then.
fun runNotices(
    was: List<ChatRun>,
    now: List<ChatRun>,
    live: List<LiveChat>,
    muted: Set<String>,
    at: Long = System.currentTimeMillis()
): List<Notice> =
    now.filterNot { isQuiet(it, at) }.mapNotNull { r ->
        val before = was.firstOrNull { it.id == r.id } ?: return@mapNotNull null
        runNotice(before, r, live.firstOrNull { it.id == r.chatId }, r.sessionId in muted)
    }

const val WAITING_MAX = 5

@Serializable
data class WaitingLine(val chatId: String, val title: String, val repo: String)

@Serializable
data class WaitingSnapshot(val total: Int = 0, val lines: List<WaitingLine> = emptyList())

fun waitingSnapshot(live: List<LiveChat>): WaitingSnapshot {
    val waiting = live.filter { it.waits }.sortedBy { it.lastActive }
    return WaitingSnapshot(
        waiting.size,
        waiting.take(WAITING_MAX).map { WaitingLine(it.id, it.title.ifBlank { UNTITLED }, repoName(it)) }
    )
}

fun WaitingLine.text() = if (repo.isEmpty()) title else "$title · $repo"

const val SESSIONS_LINK = "agentview://open?view=sessions"

private fun part(s: String) = URLEncoder.encode(s, "UTF-8")

fun chatLink(id: String) = "agentview://open?chat=${part(id)}"

// With what finds the chat on the Mac that sent the push, also when it is closed there, and the page to show after it.
fun pushedChatLink(id: String, session: String, mac: String, page: String = "", pr: Int = 0): String {
    val number = if (pr > 0) "$pr" else ""
    return chatLink(id) + listOf("session" to session, "mac" to mac, "page" to page, "pr" to number)
        .filter { it.second.isNotEmpty() }
        .joinToString("") { (name, value) -> "&$name=${part(value)}" }
}

// `type` is task, meeting, routine, or card or project for the Board.
fun rowLink(type: String, key: String) = "agentview://open?$type=${part(key)}"

fun viewLink(view: String) = "agentview://open?view=$view"

data class ShareTask(val title: String, val body: String, val url: String?)

private val URL_RE = Regex("https?://\\S+")
private const val TITLE_MAX = 120

fun shareTask(subject: String?, text: String?): ShareTask {
    val t = text?.trim().orEmpty()
    val url = URL_RE.find(t)?.value
    val lines = (if (url != null) t.replace(url, "") else t).lines().map { it.trim() }.filter { it.isNotEmpty() }
    val sub = subject?.trim()?.takeIf { it.isNotEmpty() }
    val title = (sub ?: lines.firstOrNull() ?: url ?: "Shared item").take(TITLE_MAX)
    return ShareTask(title, (if (sub != null) lines else lines.drop(1)).joinToString("\n"), url)
}

fun shareChatText(subject: String?, text: String?): String =
    listOfNotNull(
        subject?.trim()?.takeIf { it.isNotEmpty() && it != text?.trim() },
        text?.trim()?.takeIf { it.isNotEmpty() }
    ).joinToString("\n")

object Shortcut {
    const val NEW_CHAT = "new-chat"
    const val ADD_TASK = "add-task"
}
