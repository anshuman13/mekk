package no.pradhan.agentview.nativeapp.chat.waiting

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.chat.composer.LineOverBox
import no.pradhan.agentview.nativeapp.chat.composer.overBox
import no.pradhan.agentview.nativeapp.sessions.nextWaiting
import no.pradhan.agentview.nativeapp.ui.select

// After the last answer in `chat`: the next chat that waits, with Open. The app never opens it by itself.
@Composable
internal fun NextLine(hub: Hub, chat: String) {
    val answered by hub.answered.collectAsStateWithLifecycle()
    val next by hub.store.state.select(chat) { nextWaiting(it.live, chat) }
    val to = next?.takeIf { answered == chat } ?: return
    LineOverBox("Next: ${to.title.ifEmpty { "New session" }}", overBox) {
        Button("Open", { hub.open(to.id) }, size = ButtonSize.Sm)
    }
}
