package no.pradhan.agentview.nativeapp.codex.thread

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import no.pradhan.agentview.nativeapp.app.hub.HeldDoes
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.holdOn
import no.pradhan.agentview.nativeapp.app.waiting.waitingOf
import no.pradhan.agentview.nativeapp.codex.clock
import no.pradhan.agentview.nativeapp.codex.overview.BriefLine
import no.pradhan.agentview.nativeapp.codex.overview.sentence
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.protocolJson

// The cards of the brief about chats: those that wait on another Mac, and what failed or was built on any of them. The
// server of the Mac in use knows them all (server/src/integrations/waiting/card.ts). The desktop has the same in
// hub/home/others.rs.

// How often it is read while the brief names such a chat.
internal const val ELSEWHERE_MS = 5_000L

// An answered card stays away until the answer has reached its Mac. The server says for a minute that one did not.
private const val ANSWERED_MS = 70_000L

@Serializable
data class CardButton(val id: String, val label: String, val open: Boolean = false)

// text starts with the Mac it is on. detail is what Allow would run, or more words.
@Serializable
data class OtherChat(
    val chat: String,
    val title: String,
    val mac: String,
    val from: String,
    val row: String,
    val request: String,
    val head: String,
    val text: String,
    val detail: String? = null,
    val code: Boolean = false,
    val buttons: List<CardButton> = emptyList()
)

// A chat that failed or a build that ended. One on the Mac in use has no address.
@Serializable
data class Ending(
    val chat: String,
    val title: String,
    val line: String = "",
    val at: Long = 0,
    val from: String? = null,
    val run: String = ""
)

@Serializable
data class Elsewhere(
    val rows: List<OtherChat> = emptyList(),
    val failed: List<Ending> = emptyList(),
    val built: List<Ending> = emptyList()
)

internal fun aboutChat(l: BriefLine) = listOf("chat:", "failed:", "built:").any(l.key::startsWith)

// The card of a line that only the brief makes one.
internal fun Elsewhere.card(key: String): Card? {
    val id = key.substringAfter(':')
    return when (key.substringBefore(':')) {
        "chat" -> rows.firstOrNull { it.chat == id }?.let(Card::Other)
        "failed" -> failed.firstOrNull { it.chat == id }?.let(Card::Failed)
        "built" -> built.firstOrNull { it.run == id }?.let(Card::Built)
        else -> null
    }
}

// What each button of the card sends. Long answers are read in the chat.
internal fun OtherChat.presses(readOnly: Boolean): Map<Press, CardButton> {
    val picks = buttons.filter { it.id.startsWith("pick:") }
    val fits = picks.size <= CHOICES && picks.all { it.label.length <= CHOICE_CHARS }
    if (readOnly || !fits) return mapOf(Press.OpenChat to CardButton("open", Press.OpenChat.label, open = true))
    return buttons.associateBy {
        when {
            it.open -> Press.OpenChat
            it.id == "deny" -> Press.Deny
            it.id == "allow" -> Press.Allow
            it == buttons.last() -> Press.Pick
            else -> Press.Other
        }
    }
}

// With more to read the question stands on the card.
private fun otherSentence(o: OtherChat) = if (o.detail == null) "${sentence(o.head)} ${o.text}" else sentence(o.head)

internal fun otherWords(o: OtherChat): CardWords? {
    val on = "On ${o.mac}"
    return o.detail?.let { CardWords(o.text.removePrefix("$on. "), on, it) }
}

private fun failedSentence(e: Ending): String {
    val why = e.line.trim().ifEmpty { null }?.let(::sentence)
    return listOfNotNull("${e.title} failed.", "It stopped at ${clock(e.at)}.", why).joinToString(" ")
}

private fun builtSentence(e: Ending) = "${e.title} is built. ${e.line.ifEmpty { "It ended at ${clock(e.at)}." }}"

internal fun sentenceOf(card: Card.OfBrief) = when (card) {
    is Card.Other -> otherSentence(card.chat)
    is Card.Failed -> failedSentence(card.end)
    is Card.Built -> builtSentence(card.end)
}

internal fun pressesOf(card: Card.OfBrief, readOnly: Boolean) = when (card) {
    is Card.Other -> card.chat.presses(readOnly).keys
    is Card.Failed -> setOf(Press.OpenChat)
    is Card.Built -> setOf(Press.Look)
}

// What the Mac in use said last, null until it was asked. mac is the one in use.
class ElsewhereNow(private val mac: () -> String, private val read: suspend () -> String) {
    private var known by mutableStateOf<Elsewhere?>(null)
    private var answered by mutableStateOf(emptyMap<String, Long>())
    val now get() = known?.let { k -> k.copy(rows = k.rows.filter { it.request !in answered }) }

    suspend fun look() {
        val of = mac()
        val got = attempt { protocolJson.decodeFromString(Elsewhere.serializer(), read()) }.getOrNull()
        // You switched Macs while it was read.
        if (of != mac()) return
        val at = System.currentTimeMillis()
        answered = answered.filterValues { at - it < ANSWERED_MS }
        // Without an answer what was read before stays.
        known = got ?: known ?: Elsewhere()
    }

    fun answered(request: String) {
        answered = answered + (request to System.currentTimeMillis())
    }

    fun reset() {
        known = null
    }
}

// It goes to the Mac in use, which passes it on and keeps it while the other one is away.
internal fun Hub.answerOther(o: OtherChat, b: CardButton) {
    if (!writes.allowed()) return
    val line = when (b.id) {
        "allow" -> "Allowed for ${o.title}"
        "deny" -> "Denied for ${o.title}"
        else -> "${o.title} goes on: ${lower(b.label)}"
    }
    val body = buildJsonObject {
        put("row", o.row)
        put("request", o.request)
        put("button", b.id)
    }.toString()
    val sent = {
        elsewhere.answered(o.request)
        viewModelScope.launch(Dispatchers.IO) { waitingOf(app).over(o.request) }
        Unit
    }
    val send = holdOn(origin.value, client) { it.pressElsewhere(body) }
    answers.hold(o.request, o.chat, line, send, HeldDoes(sent = sent))
    sayHeld(o.request, line)
}
