package no.pradhan.agentview.nativeapp.app.waiting

import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.app.quiet.Quiet
import no.pradhan.agentview.nativeapp.app.quiet.lastNight

// How long the message has to come after the night. Then the chats show by themselves.
private const val WAIT_MS = 5 * 60_000L

// While the nights are off, a message is the one of today this long.
private const val TODAY_MS = 18 * 3_600_000L
private const val HELD_MAX = 1000

// The message of the morning, as Mordin sent it at `at`. `opened`: on one of your devices.
@Serializable
data class Said(
    val title: String,
    val text: String,
    val at: Long,
    val posted: Boolean = false,
    val swiped: Boolean = false,
    val opened: Boolean = false
)

// `held`: what waited in the night that began at `night`. It stays away while the message stands for it. `since`: when
// the phone first looked after that night. server/src/integrations/waiting/morning.ts does the same on a Mac.
@Serializable
data class Morning(
    val night: Long = 0,
    val held: List<String> = emptyList(),
    val since: Long = 0,
    val said: Said? = null,
    val openedAt: Long = 0
) {
    fun holds(c: WaitingChat) = c.asks.all { it in held }

    fun told(title: String, text: String, at: Long) =
        if (at <= (said?.at ?: 0)) this else copy(said = Said(title, text, at, opened = at <= openedAt))

    // What you opened can come before the message itself.
    fun opened(at: Long) = copy(
        openedAt = maxOf(at, openedAt),
        said = said?.let { if (it.at <= at) it.copy(opened = true) else it }
    )

    fun inNight(from: Long, chats: List<WaitingChat>): Morning {
        val all = (if (night == from) held else emptyList()) + chats.flatMap { it.asks }
        return copy(night = from, held = all.distinct().takeLast(HELD_MAX), since = 0)
    }
}

fun WaitingState.posted() = copy(morning = morning.copy(said = morning.said?.copy(posted = true)))

// `chats`: what the places may show. `post`: the message, when it comes up now. `wake`: when to look again.
class AfterNight(
    val state: WaitingState,
    val chats: List<WaitingChat> = state.chats,
    val post: Said? = null,
    val wake: Long? = null
)

fun WaitingState.afterNight(q: Quiet, now: Long): AfterNight {
    val night = lastNight(q, now)
    if (night != null && now < night.to) return AfterNight(copy(morning = morning.inNight(night.from, chats)))
    val said = morning.said?.takeIf { it.at >= (night?.from ?: (now - TODAY_MS)) }
    val stands = said?.takeUnless { it.opened }
    val post = stands?.takeUnless { it.posted }
    val m = morning.copy(since = if (morning.since == 0L) now else morning.since)
    val free = copy(morning = m.copy(held = emptyList()))
    val due = m.since + WAIT_MS
    return when {
        m.held.isEmpty() -> AfterNight(free, post = post)
        said?.opened == true || (stands?.swiped == true && !chats.all(m::holds)) ->
            AfterNight(free.noted(m.held), post = post)
        stands == null && (night == null || now >= due) -> AfterNight(free)
        else -> {
            val shown = chats.filterNot(m::holds)
            AfterNight(copy(morning = m), shown, post, wake = due.takeIf { stands == null })
        }
    }
}
