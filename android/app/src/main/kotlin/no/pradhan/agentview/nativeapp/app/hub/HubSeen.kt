package no.pradhan.agentview.nativeapp.app.hub

import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.chat.StoreState
import no.pradhan.agentview.nativeapp.net.ServerMessage
import no.pradhan.agentview.nativeapp.net.attempt
import no.pradhan.agentview.nativeapp.net.frontCmd
import no.pradhan.agentview.nativeapp.sessions.withMark

// Which chats you have seen. The server decides and keeps it; the phone only says which chat is on screen.

internal fun Hub.watchSeen() {
    viewModelScope.launch {
        var before: OnScreen? = null
        combine(
            combine(foregroundNow, shell.chatShows, connected) { up, shows, on -> up && shows && on },
            store.state.map(::onScreen).distinctUntilChanged()
        ) { visible, chat -> chat?.takeIf { visible } }.distinctUntilChanged().collect { now ->
            if (now != null && reportsSeen(before, now) && !readOnly) launch { attempt { api.markSeen(now.session) } }
            before = now
        }
    }
}

// Tells the server when you look at the open chat and when you leave it, so one you left can notify. One word at a
// time, so the last one counts, and once more on a new link, as it may have changed while the stream opened.
internal fun Hub.watchFront() {
    viewModelScope.launch {
        combine(foregroundNow, shell.chatShows, connected) { up, shows, on -> (up && shows).takeIf { on } }
            .distinctUntilChanged().collect { front -> if (front != null) trySend(frontCmd(front), store.wanted) }
    }
}

// A chat was pinned or muted on some device.
internal fun Hub.setPins(m: ServerMessage.Pins) {
    workspace.update { it.copy(pins = m.pins) }
    holdMuted(m.mutes.toSet())
}

private fun Hub.holdMuted(ids: Set<String>) {
    muted.value = ids
    prefs.edit().putStringSet("muted", ids).apply()
}

private const val MUTES_SENT = "mutesSent"

// Reads the muted chats. The ones an older version kept on this phone alone go to the server first, once.
internal suspend fun Hub.syncMuted() {
    val from = origin.value
    var ids = api.mutes().toSet()
    if (!prefs.getBoolean(MUTES_SENT, false) && !readOnly) {
        val own = muted.value - ids
        own.forEach { api.mute(it, true) }
        ids = ids + own
        prefs.edit().putBoolean(MUTES_SENT, true).apply()
    }
    if (from == origin.value) holdMuted(ids)
}

fun Hub.mute(sessionId: String, on: Boolean) = write(
    "Could not ${if (on) "mute" else "unmute"} the chat. Try again."
) {
    api.mute(sessionId, on)
    holdMuted(if (on) muted.value + sessionId else muted.value - sessionId)
}

internal fun Hub.setMark(m: ServerMessage.Seen) {
    newMarks[m.sessionId] = m
    workspace.update { it.copy(saved = it.saved.withMark(m)) }
}

data class OnScreen(val session: String, val unseen: Boolean)

// The chat whose transcript you can see now, once the server's messages are in it.
fun onScreen(s: StoreState): OnScreen? {
    val chat = s.live.firstOrNull { it.id == s.shownId }?.takeIf { s.settled }
    return chat?.sessionId?.let { OnScreen(it, chat.unseen) }
}

// A chat is reported when it comes on screen and when a turn of it ends there.
fun reportsSeen(before: OnScreen?, now: OnScreen?) = now != null && (now.unseen || now.session != before?.session)
