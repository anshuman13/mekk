package no.pradhan.agentview.nativeapp.app.waiting

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import no.pradhan.agentview.nativeapp.net.ChatRun
import no.pradhan.agentview.nativeapp.net.LiveChat
import no.pradhan.agentview.nativeapp.sessions.ChatState
import no.pradhan.agentview.nativeapp.sessions.needsYou
import no.pradhan.agentview.nativeapp.ui.UNTITLED

// What a chat waits with, as the lists of its Mac say (Waits in server/src/integrations/waiting/rows.ts).
data class Waits(
    val chat: String,
    val session: String,
    val title: String,
    val since: Long,
    val asks: List<String>,
    val request: JsonObject? = null,
    val ofTask: Boolean = false,
    val run: ChatRun? = null
) {
    private val questions get() = run?.takeIf { it.engine }?.rounds.orEmpty().filter { it.outcome == QUESTION }

    // Changes with what it shows. A build can ask the next question when one of two is answered.
    val from get() = (asks.take(1) + questions.map { "${it.at} ${it.line}" }).joinToString("\n")
}

private const val QUESTION = "question"

private fun askOf(r: ChatRun): String {
    val asked = r.rounds.lastOrNull { it.outcome == QUESTION }?.at?.takeIf { r.engine && it > 0 }
    return "run:${r.id}:${asked ?: r.round}"
}

internal fun isQuiet(r: ChatRun, at: Long) = r.kind == "build" && (r.until ?: 0) > at

private fun closedChats(live: List<LiveChat>, runs: List<ChatRun>) = runs
    .filter { r -> r.needsYou && live.none { it.id == r.chatId } }
    .map { r ->
        val at = r.rounds.lastOrNull()?.at ?: r.startedAt
        val chat = LiveChat(r.chatId.ifEmpty { r.sessionId }, r.title, sessionId = r.sessionId, lastActive = at)
        chat.copy(pending = 1) to r
    }

// An older Mac does not say what waits in a chat, only the first request.
private fun asksOf(c: LiveChat): List<String> = when {
    c.quietTurns -> emptyList()
    c.asks.isNotEmpty() -> c.asks
    c.pending > c.quiet -> listOfNotNull((c.request?.get("id") as? JsonPrimitive)?.content)
    else -> emptyList()
}

// The chats that wait, in the order of Needs you. A muted one and a build before its stop time stay out.
fun waitsOf(live: List<LiveChat>, runs: List<ChatRun>, muted: Set<String>, at: Long): List<Waits> {
    val closed = closedChats(live, runs).toMap()
    return needsYou(live + closed.keys).filter { it.state == ChatState.Needs && it.chat.sessionId !in muted }
        .mapNotNull { (c) ->
            val run = closed[c] ?: runs.firstOrNull { it.id == c.run?.id }
            val needs = run?.takeIf { it.needsYou && !isQuiet(it, at) }
            val asked = if (c in closed) emptyList() else asksOf(c)
            val asks = asked + listOfNotNull(needs?.let(::askOf))
            if (asks.isEmpty()) return@mapNotNull null
            val title = c.title.ifBlank { UNTITLED }
            val request = c.request.takeIf { asked.isNotEmpty() }
            Waits(c.id, c.sessionId.orEmpty(), title, c.lastActive, asks, request, c.ofTask, needs)
        }
}

// Long input is cut in the live list (server/src/integrations/waiting/cutInput.ts).
private const val CUT = 4000
private const val CUT_END = "\n\u2026"

fun wasCut(v: JsonElement?): Boolean = when (v) {
    is JsonPrimitive -> v.isString && v.content.length == CUT + CUT_END.length && v.content.endsWith(CUT_END)
    is JsonObject -> v.values.any(::wasCut)
    is JsonArray -> v.any(::wasCut)
    null -> false
}
