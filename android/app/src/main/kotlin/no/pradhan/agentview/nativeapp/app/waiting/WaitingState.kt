package no.pradhan.agentview.nativeapp.app.waiting

import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.app.Notice
import no.pradhan.agentview.nativeapp.app.push.sameAddress

private const val RANG_MAX = 500
private const val ANSWERED_MAX = 100

// The list of a Mac can still have a request that was answered this short ago.
private const val LATE_MS = 10_000L

// One chat that waits, on the Mac in `notice.origin`. `asks`: everything that waits in it, each time it came.
// `from`: what the event stream made it of, so the same is not read again. `sent`: when the push with it left the Mac.
@Serializable
data class WaitingChat(
    val notice: Notice,
    val asks: List<String>,
    val since: Long,
    val from: String = "",
    val sent: Long = 0
) {
    // What it shows, by the same name on the Mac.
    val ask get() = notice.waits

    fun isOn(mac: String) = notice.origin == mac || sameAddress(notice.origin, mac)
}

// What came of a press, in the first place until `until`.
@Serializable
data class Note(
    val notice: Notice,
    val text: String,
    val detail: String = "",
    val offer: Offer = Offer.Nothing,
    val until: Long
)

// `rang`: the requests that made their sound. `answered`: the ones that are over, and when, as a push can come late.
// `swiped`: what you swiped away, by place.
@Serializable
data class WaitingState(
    val chats: List<WaitingChat> = emptyList(),
    val rang: List<String> = emptyList(),
    val answered: Map<String, Long> = emptyMap(),
    val swiped: Map<Int, List<String>> = emptyMap(),
    val note: Note? = null,
    val morning: Morning = Morning()
) {
    private fun isOver(ask: String, at: Long) = answered[ask]?.let { at <= it } == true

    // All that waits on `mac`, in place of what was known of it. Of the others stay the ones that push to this phone.
    fun heard(mac: String, now: List<WaitingChat>, pushes: (String) -> Boolean, at: Long) = copy(
        chats = onlyOf(mac, pushes).chats.filterNot { it.isOn(mac) } +
            now.filterNot { isOver(it.ask, at - LATE_MS) }
    )

    fun onlyOf(mac: String, pushes: (String) -> Boolean) =
        copy(chats = chats.filter { it.isOn(mac) || pushes(it.notice.origin) })

    fun pushed(c: WaitingChat): WaitingState {
        val same = chats.filter { it.isOn(c.notice.origin) && (it.notice.chatId == c.notice.chatId || it.ask == c.ask) }
        if (isOver(c.ask, c.sent) || same.any { it.sent > c.sent }) return this
        return copy(chats = chats - same.toSet() + c)
    }

    // Its push can come after what you see about your own answer, which stays.
    fun over(ask: String, at: Long) = copy(
        chats = chats.filterNot { it.ask == ask },
        answered = (answered - ask + (ask to at)).entries.toList().takeLast(ANSWERED_MAX).associate { it.toPair() },
        note = note?.takeIf { it.notice.waits != ask || it.offer != Offer.Answers }
    )

    // You pressed a button, and `next` says what came of it.
    fun pressed(ask: String, at: Long, next: Note?) =
        over(ask, at).let { s -> s.copy(note = next ?: s.note?.takeIf { it.notice.waits != ask }) }

    // You took the answer back, and its Mac may not be the one in use.
    fun back(n: Notice, at: Long) =
        if (chats.any { it.ask == n.waits }) this else copy(chats = chats + WaitingChat(n, listOf(n.waits), at))

    // A note you swipe away gives its place to the next chat.
    fun swipedAway(place: Int, asks: List<String>) =
        if (note != null && NOTE_ASK in asks) copy(note = null) else copy(swiped = swiped + (place to asks))

    fun noted(asks: List<String>): WaitingState {
        val fresh = asks.filterNot { it in rang }.distinct()
        return if (fresh.isEmpty()) this else copy(rang = (rang + fresh).takeLast(RANG_MAX))
    }

    // They show now. A new one brings back what you swiped away.
    fun told(shown: List<WaitingChat>, news: List<WaitingChat>) = noted(shown.flatMap { it.asks })
        .let { if (news.isEmpty()) it else it.copy(swiped = emptyMap()) }

    fun rings(c: WaitingChat) = c.asks.any { it !in rang }
}
