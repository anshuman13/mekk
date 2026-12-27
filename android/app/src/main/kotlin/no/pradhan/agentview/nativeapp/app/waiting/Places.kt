package no.pradhan.agentview.nativeapp.app.waiting

import no.pradhan.agentview.nativeapp.app.KeptAnswer
import no.pradhan.agentview.nativeapp.app.Notice
import no.pradhan.agentview.nativeapp.app.NoticeAsk
import no.pradhan.agentview.nativeapp.app.OPEN_FOR_ALL
import no.pradhan.agentview.nativeapp.app.about
import no.pradhan.agentview.nativeapp.app.buttonLabels
import no.pradhan.agentview.nativeapp.app.quoted
import no.pradhan.agentview.nativeapp.codex.clock

const val FIRST_PLACE = 1
const val LINE_PLACE = 2

// The message of the morning, which is no place for chats.
const val MORNING_PLACE = 3
private const val NAMED = 3

// How long a note stands.
const val NOTE_MS = 60_000L

// Names a note among what the places tell of.
const val NOTE_ASK = "note"

// Which buttons the first place has: those of the request, those of an answer that waits for its Mac, what
// the chat should do instead after Deny, or none.
enum class Offer { Answers, Kept, Instead, Nothing }

// One of the at most two notifications about chats that wait. `asks`: what it tells of. `count`: how many chats.
data class Place(
    val title: String,
    val text: String,
    val detail: String = "",
    val notice: Notice? = null,
    val offer: Offer = Offer.Nothing,
    val asks: List<String> = emptyList(),
    val count: Int = 1,
    val at: Long = 0,
    // When it goes by itself.
    val until: Long = 0,
    // The answer that waits.
    val key: String = ""
)

private fun chatsLine(titles: List<String>): String {
    if (titles.size < 2) return titles.firstOrNull()?.let { "$it waits too" }.orEmpty()
    val more = titles.size - NAMED
    val parts = if (more > 0) titles.take(NAMED) + "$more more" else titles
    return "${titles.size} more chats wait: ${parts.dropLast(1).joinToString()} and ${parts.last()}"
}

// An answer that waits for its Mac.
data class KeptFor(val title: String, val mac: String)

private fun keptLine(kept: List<KeptFor>): String {
    if (kept.size < 2) return kept.firstOrNull()?.let { "Your answer to ${it.title} waits for ${it.mac}" }.orEmpty()
    val macs = kept.map { it.mac }.distinct()
    val names = if (macs.size > 1) "${macs.dropLast(1).joinToString()} and ${macs.last()}" else macs[0]
    return "${kept.size} answers wait for $names"
}

// shared/chat/waitingLine.ts is the same for the Mac; shared/fixtures/waiting-line.json holds the cases of both.
fun othersLine(titles: List<String>, kept: List<KeptFor> = emptyList()) =
    listOf(chatsLine(titles), keptLine(kept)).filter { it.isNotEmpty() }.joinToString(". ")

// What a chat asks, and what stands under it. Of a request that does not show whole there is only what it does.
internal fun askWords(n: Notice): Pair<String, String> = when {
    n.ask == NoticeAsk.Permission ->
        n.title to if (n.cut && n.body != n.detail) "${n.body}. $OPEN_FOR_ALL" else n.detail
    n.build != null -> n.body to n.detail.removePrefix(n.body).trim('\n')
    n.ask == NoticeAsk.Question -> n.body to if (buttonLabels(n.options) == n.options) "" else n.detail
    else -> n.body to ""
}

private fun asking(c: WaitingChat): Place {
    val (text, detail) = askWords(c.notice)
    return Place(c.notice.about(), text, detail, c.notice, Offer.Answers, listOf(c.ask), at = c.since)
}

private fun telling(n: Note): Place {
    val at = n.until - NOTE_MS
    return Place(n.notice.about(), n.text, n.detail, n.notice, n.offer, listOf(NOTE_ASK), at = at, until = n.until)
}

private fun waiting(a: KeptAnswer): Place {
    val mac = a.notice.mac
    val said = quoted(a.said)
    val (text, detail) = if (a.tried == 0L) {
        "Your answer has not arrived" to "$mac is asleep or offline. $said is kept and goes out when it is back."
    } else {
        "$mac does not answer yet" to "Tried at ${clock(a.tried)}. $said goes out by itself when it is back."
    }
    return Place(a.notice.about(), text, detail, a.notice, Offer.Kept, listOf(a.key), at = a.at, key = a.key)
}

internal fun Notice.chatName() = chat.ifEmpty { sub }

// The chat that has waited longest, and one line for the others. A note stands before it. A chat on a Mac that answers
// goes before an answer that waits for its Mac, and one on that same Mac comes after it.
fun placesOf(chats: List<WaitingChat>, kept: List<KeptAnswer> = emptyList(), note: Note? = null): Map<Int, Place> {
    val all = chats.filter { it.ask != note?.notice?.waits }.sortedWith(compareBy({ it.since }, { it.notice.chatId }))
    val chat = if (note == null) all.firstOrNull { c -> kept.none { c.isOn(it.notice.origin) } } else null
    val answer = if (note == null && chat == null) kept.firstOrNull() else null
    val first = note?.let(::telling) ?: chat?.let(::asking) ?: answer?.let(::waiting)
    val others = all.filter { it !== chat }
    val away = kept.filter { it !== answer }
    val line = othersLine(others.map { it.notice.chat }, away.map { KeptFor(it.notice.chatName(), it.notice.mac) })
    val asks = others.map { it.ask } + away.map { it.key }
    return buildMap {
        if (first != null) put(FIRST_PLACE, first)
        // Android puts the older one below.
        if (first != null && line.isNotEmpty()) {
            put(LINE_PLACE, Place("Mekk", line, asks = asks, count = maxOf(1, others.size), at = first.at - 1))
        }
    }
}
