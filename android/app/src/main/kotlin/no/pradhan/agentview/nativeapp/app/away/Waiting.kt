package no.pradhan.agentview.nativeapp.app.away

import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.knownMacs
import no.pradhan.agentview.nativeapp.app.share.ShareJob
import no.pradhan.agentview.nativeapp.app.share.sendWaiting
import no.pradhan.agentview.nativeapp.app.share.sharedAgain
import no.pradhan.agentview.nativeapp.app.share.takeBackShared
import no.pradhan.agentview.nativeapp.chat.composer.restoreUnsent
import no.pradhan.agentview.nativeapp.net.Api
import no.pradhan.agentview.nativeapp.net.Queued

private const val AGAIN_MS = 60_000L

// Keeps a message for its Mac, also when the app is closed. False when too many wait.
internal fun Hub.keep(q: Queued): Boolean = outbox.add(q).also {
    if (it) ShareJob.arm(app) else notify("Too many unsent messages")
}

// While the app is open, what waits for a Mac that is not in use goes there too. The one in use gets its own on
// connect.
internal fun Hub.watchWaiting(): Job = viewModelScope.launch {
    foregroundNow.collectLatest { up ->
        while (up) {
            if (!readOnly && outbox.items.value.isNotEmpty()) sendToOthers()
            delay(AGAIN_MS)
        }
    }
}

private suspend fun Hub.sendToOthers() {
    followAddresses()
    if (connected.value && outbox.waits(origin.value)) flushOutbox()
    outbox.sendWaiting(client, except = origin.value)
    giveBackRefused()
}

// A Mac can answer on a new address, and two can share a name. So a message moves only to one that has its chat.
internal suspend fun Hub.followAddresses() {
    for (mac in knownMacs().filter { it.was.isNotEmpty() }) {
        val left = { outbox.items.value.filter { it.mac in mac.was } }
        val here = left().map { it.chat }.distinct().filter { Api({ mac.url }, client).hasChat(it) }
        left().filter { it.chat in here }.forEach { q -> outbox.change(q.id) { it.copy(mac = mac.url) } }
    }
}

// Puts what a Mac refused back in the box of its chat, or on the page of Share when that is free. It is in the draft
// before it leaves the outbox, so an app that stops between the two loses nothing.
internal fun Hub.giveBackRefused() {
    val refused = outbox.items.value.filter { it.why.isNotEmpty() }
    // The oldest ends up on top.
    val back = refused.asReversed().filter { q ->
        if (q.shared) shared.compareAndSet(null, sharedAgain(q)) else backInBox(q)
    }
    back.forEach { outbox.cancel(it.id) }
    if (back.isNotEmpty()) notify(back.map { "Not sent: ${it.why}" }.distinct().joinToString("\n"))
}

private fun Hub.backInBox(q: Queued): Boolean {
    val now = draft(q.chat)
    // It can be there already, from an app that stopped before the outbox was written.
    if (now != q.text && !now.startsWith("${q.text}\n")) setDraft(q.chat, restoreUnsent(now, q.text))
    draftChanged.tryEmit(q.chat)
    return true
}

// Undo of a message that waits.
internal fun Hub.takeBack(q: Queued) {
    if (q.shared) return takeBackShared(q.id)
    outbox.take(q.id)?.let(::backInBox)
}
