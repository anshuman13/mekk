package no.pradhan.agentview.nativeapp.chat.waiting

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.away.goesLine
import no.pradhan.agentview.nativeapp.app.away.takeBack
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.openWaiting
import no.pradhan.agentview.nativeapp.app.hub.sendNow
import no.pradhan.agentview.nativeapp.app.hub.takeBackQueued
import no.pradhan.agentview.nativeapp.chat.account.goesText
import no.pradhan.agentview.nativeapp.chat.composer.LineOverBox
import no.pradhan.agentview.nativeapp.chat.composer.overBox
import no.pradhan.agentview.nativeapp.chat.transcript.Late
import no.pradhan.agentview.nativeapp.codex.meetingWhen
import no.pradhan.agentview.nativeapp.net.Away
import no.pradhan.agentview.nativeapp.net.SessionInfo
import no.pradhan.agentview.nativeapp.settings.usedMac
import no.pradhan.agentview.nativeapp.ui.select

// What waits in `chat`: the messages the server has, then those still on the phone.
@Composable
internal fun rememberWaiting(hub: Hub, chat: String, compacting: Boolean): List<WaitingMessage> {
    val queued by hub.store.state.select(chat, compacting) { s ->
        if (s.shownId == chat) waitingMessages(s.events, compacting = compacting) else emptyList()
    }
    val outbox by hub.outbox.items.collectAsStateWithLifecycle()
    val mac by hub.origin.collectAsStateWithLifecycle()
    val unsent = remember(outbox, chat, mac) {
        waitingMessages(emptyList(), outbox.filter { it.chat == chat && it.mac == mac })
    }
    return queued + unsent
}

// The next message that waits, as one line above the box. A tap opens all of them. One alone that waits for a Mac or
// for the account says when it goes.
@Composable
internal fun WaitingStrip(hub: Hub, chat: String, session: SessionInfo?) {
    val compacting = session?.compacting == true
    val messages = rememberWaiting(hub, chat, compacting)
    val first = messages.firstOrNull() ?: return
    val goes = if (messages.size == 1) goesLater(hub, first, session) else null
    if (goes != null) return OneRow(hub, chat, first, goes)
    val held = rememberHeld(session)
    val line = if (first.unsent) {
        unsentLine(messages.size)
    } else {
        waitingLine(messages.size, held, compacting)
    }
    StripRow(hub, chat, waitingNext(messages)) {
        if (first.sending) Late(first.id)
        if (line.isNotEmpty()) Text(line, style = Type.subheadline, color = palette.fgMuted)
        if (WaitingAction.SendNow in first.actions) SendNow(hub, chat, first)
    }
}

// When one alone goes, null when it goes by itself after the turn.
@Composable
private fun goesLater(hub: Hub, message: WaitingMessage, session: SessionInfo?): String? = when {
    message.unsent -> goesNow(hub)
    WaitingAction.Remove !in message.actions -> null
    else -> session?.onAccount?.let { goesText(it, System.currentTimeMillis()) }
}

@Composable
private fun rememberHeld(session: SessionInfo?): Held? {
    val (held, waits) = session?.queueHeld to session?.onAccount?.waits
    return remember(held, waits) {
        val signIn = waits?.signedOut == true
        val until = held?.until?.let { meetingWhen(it, System.currentTimeMillis()) }
        if (held == null && !signIn) null else Held(until, signIn)
    }
}

// When a message that is still on the phone goes, null while the Mac answers.
@Composable
private fun goesNow(hub: Hub): String? {
    val away by hub.shell.away.collectAsStateWithLifecycle()
    val mac = usedMac(hub)
    return when (away) {
        Away.Mac -> goesLine(mac)
        Away.Network -> goesLine(null)
        Away.No, Away.Mordin -> null
    }
}

@Composable
private fun OneRow(hub: Hub, chat: String, message: WaitingMessage, goes: String) {
    val back = {
        if (message.unsent) {
            hub.outbox.items.value.firstOrNull { it.id == message.id }?.let(hub::takeBack)
        } else {
            hub.takeBackQueued(message, chat)
        }
        Unit
    }
    Column {
        StripRow(hub, chat, "Next: ${message.line}") {
            Button(if (message.unsent) "Undo" else "Take it back", back, size = ButtonSize.Sm)
        }
        Text(
            goes,
            Modifier.padding(horizontal = Tokens.headPad + Tokens.sp4, vertical = Tokens.sp2),
            style = Type.footnote,
            color = palette.fgMuted
        )
    }
}

@Composable
private fun StripRow(hub: Hub, chat: String, text: String, actions: @Composable RowScope.() -> Unit) = LineOverBox(
    text,
    overBox.clickable(onClickLabel = "Show waiting messages") { hub.openWaiting(chat) },
    action = actions
)

// Gone once tapped, until the server answers.
@Composable
private fun SendNow(hub: Hub, chat: String, message: WaitingMessage) {
    var tapped by remember(chat) { mutableStateOf<String?>(null) }
    if (message.id == tapped) return
    val send = {
        tapped = message.id
        hub.sendNow(message.id, chat) { tapped = null }
    }
    IconBtn(WaitingAction.SendNow.icon, WaitingAction.SendNow.label, send, enabled = !hub.readOnly)
}
