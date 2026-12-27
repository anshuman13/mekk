package no.pradhan.agentview.nativeapp.app.push

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import no.pradhan.agentview.nativeapp.app.BuildQuestion
import no.pradhan.agentview.nativeapp.app.KnownMac
import no.pradhan.agentview.nativeapp.app.Notice
import no.pradhan.agentview.nativeapp.app.NoticeCall
import no.pradhan.agentview.nativeapp.app.NoticeKind
import no.pradhan.agentview.nativeapp.app.asked
import no.pradhan.agentview.nativeapp.app.asksBuild
import no.pradhan.agentview.nativeapp.app.macName
import no.pradhan.agentview.nativeapp.app.pushedChatLink
import no.pradhan.agentview.nativeapp.app.quiet.Quiet
import no.pradhan.agentview.nativeapp.app.rowLink
import no.pradhan.agentview.nativeapp.app.viewLink
import no.pradhan.agentview.nativeapp.net.parsePending
import no.pradhan.agentview.nativeapp.net.protocolJson
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

private const val VERSION = 1

// What `ask` names waits no longer. It has no words, which older versions of the app leave out.
const val ANSWERED_KIND = "answered"

// New hours of the quiet nights, without words too.
const val QUIET_KIND = "quiet"

// An answered push with this before its day says that you opened the message of the morning.
const val MORNING_ASK = "morning:"

@Serializable
data class PushTarget(val type: String, val id: String, val profile: String? = null)

@Serializable
data class PushAction(val type: String, val label: String, val url: String, val method: String = "")

// What a push holds once decrypted (shared/node/pushPayload.ts).
@Serializable
data class PushPayload(
    val v: Int,
    val sent: Long,
    val title: String,
    val origin: String = "",
    val text: String = "",
    val actions: List<PushAction> = emptyList(),
    val kind: String = "",
    val target: PushTarget? = null,
    val run: String = "",
    // The page of the chat's project that a press opens, after the chat.
    val page: String = "",
    // The pull request of the page "pull".
    val pr: Int = 0,
    val inRun: Boolean = false,
    val sessionId: String = "",
    // Only its id when the whole request did not fit.
    val request: JsonObject? = null,
    // What a build asks, only its task when the whole question did not fit.
    val question: BuildQuestion? = null,
    // A chat that waits: what it shows, everything that waits in it, since when, and quiet while you use the Mac.
    val ask: String = "",
    val asks: List<String> = emptyList(),
    val at: Long = 0,
    val quiet: Boolean = false,
    val ofTask: Boolean = false,
    val hours: Quiet? = null,
    // The message of the morning.
    val morning: Boolean = false
) {
    val chat get() = target?.takeIf { it.type == "chat" }?.id
}

private val WORDLESS = setOf(ANSWERED_KIND, QUIET_KIND)

fun parsePush(content: ByteArray): PushPayload? =
    runCatching { protocolJson.decodeFromString(PushPayload.serializer(), content.decodeToString()) }.getOrNull()
        ?.takeIf { it.v == VERSION && (it.title.isNotBlank() || it.kind in WORDLESS) }

private fun HttpUrl.address() = Triple(scheme, host, port)

// The same scheme, host and port.
fun sameAddress(a: String, b: String): Boolean {
    val at = a.toHttpUrlOrNull()?.address() ?: return false
    return at == b.toHttpUrlOrNull()?.address()
}

fun kindOf(p: PushPayload) = when (p.kind) {
    "needs" -> NoticeKind.Approval
    "failed" -> NoticeKind.Failed
    else -> NoticeKind.Finished
}

// The notice a push shows as. Buttons go only to an address this phone is registered at: a chat's to its Mac, the
// others to Mordin.
fun pushNotice(p: PushPayload, state: PushState, known: List<KnownMac> = emptyList()): Notice {
    val chat = p.chat ?: return mordinNotice(p, state.hub)
    val mac = state.places.map { it.url }.firstOrNull { sameAddress(it, p.origin) }
    val request = p.request
    val lines = p.text.split('\n', limit = 2)
    val n = Notice(
        kindOf(p),
        chat,
        p.title,
        lines.last(),
        sub = if (lines.size > 1) lines[0] else "",
        run = p.run.isNotEmpty() || mac == null,
        runId = p.run,
        requestId = (request?.get("id") as? JsonPrimitive)?.contentOrNull.orEmpty(),
        at = p.sent,
        link = pushedChatLink(chat, p.sessionId, mac.orEmpty(), p.page, p.pr),
        origin = mac.orEmpty(),
        mac = mac?.let { macName(known, it) }.orEmpty(),
        chat = lines[0],
        waits = p.ask,
        ofTask = p.ofTask
    )
    val open = request?.let(::parsePending)
    return when {
        // A build whose chat is closed on the Mac names no chat, so an answer would not reach it.
        p.question != null -> asksBuild(n, p.question, answers = mac != null && chat.isNotEmpty())
        open == null || mac == null -> n
        else -> asked(n.copy(body = lines[0], sub = ""), listOf(open))
    }
}

private fun mordinNotice(p: PushPayload, hub: String): Notice {
    val mordin = sameAddress(p.origin, hub)
    return Notice(
        kindOf(p),
        chatId = "",
        p.title,
        p.text,
        detail = p.text,
        run = true,
        at = p.sent,
        link = targetLink(p.target, mordin),
        mordin = mordin,
        calls = p.actions.filter { it.type == "view" || (it.method == "POST" && sameAddress(it.url, hub)) }
            .map { NoticeCall(it.label, it.url, opens = it.type == "view") }
    )
}

private val ROWS = setOf("task", "meeting", "routine")
private val VIEWS =
    listOf("tasks", "sessions", "brief", "go").associateWith { it } + ("mordin" to "assistant")

private fun targetLink(t: PushTarget?, mordin: Boolean) = when {
    t != null && t.type in ROWS && t.profile != null -> rowLink(t.type, "${t.profile}:${t.id}")
    else -> viewLink(VIEWS[t?.id].takeIf { t?.type == "view" } ?: if (mordin) "assistant" else "sessions")
}
