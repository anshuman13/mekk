package no.pradhan.agentview.nativeapp.chat.waiting

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.IconBtn
import io.github.anshuman13.tilework.OneLine
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.away.goesLine
import no.pradhan.agentview.nativeapp.app.away.takeBack
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.openWaiting
import no.pradhan.agentview.nativeapp.app.hub.sendNow
import no.pradhan.agentview.nativeapp.app.usedMac
import no.pradhan.agentview.nativeapp.chat.transcript.Late
import no.pradhan.agentview.nativeapp.codex.meetingWhen
import no.pradhan.agentview.nativeapp.net.Away
import no.pradhan.agentview.nativeapp.net.SessionInfo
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

// The next message that waits, as one line above the box. A tap opens all of them. One alone that waits for a Mac says
// when it goes.
@Composable
internal fun WaitingStrip(hub: Hub, chat: String, session: SessionInfo?) {
    val compacting = session?.compacting == true
    val messages = rememberWaiting(hub, chat, compacting)
    val first = messages.firstOrNull() ?: return
    val goes = goesNow(hub)
    if (first.unsent && messages.size == 1 && goes != null) return UnsentRow(hub, chat, first, goes)
    val held = session?.queueHeld
    val until = remember(held) { held?.until?.let { meetingWhen(it, System.currentTimeMillis()) } }
    val line = if (first.unsent) {
        unsentLine(messages.size)
    } else {
        waitingLine(messages.size, held != null, until, compacting)
    }
    StripRow(hub, chat) {
        OneLine(
            waitingNext(messages),
            Modifier.weight(1f),
            style = Type.subheadline,
            color = palette.fgMuted,
            inRow = true,
            popup = false
        )
        if (first.sending) Late(first.id)
        if (line.isNotEmpty()) Text(line, style = Type.subheadline, color = palette.fgMuted)
        if (WaitingAction.SendNow in first.actions) SendNow(hub, chat, first)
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
private fun UnsentRow(hub: Hub, chat: String, message: WaitingMessage, goes: String) = StripRow(hub, chat) {
    Column(Modifier.weight(1f)) {
        OneLine(message.line, style = Type.body, color = palette.fg, popup = false)
        Text(goes, style = Type.subheadline, color = palette.fgMuted)
    }
    val undo = { hub.outbox.items.value.firstOrNull { it.id == message.id }?.let(hub::takeBack) }
    Button("Undo", { undo() }, variant = ButtonVariant.Plain)
}

@Composable
private fun StripRow(hub: Hub, chat: String, content: @Composable RowScope.() -> Unit) = Row(
    Modifier.fillMaxWidth().heightIn(min = Tokens.touch)
        .clickable(onClickLabel = "Show waiting messages") { hub.openWaiting(chat) }
        .padding(horizontal = Tokens.listPad),
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(Tokens.sp4)
) {
    TileworkIcon("history", null, Tokens.icon, tint = palette.fgMuted)
    content()
}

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
