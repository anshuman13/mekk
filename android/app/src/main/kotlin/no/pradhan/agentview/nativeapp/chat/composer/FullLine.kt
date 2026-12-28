package no.pradhan.agentview.nativeapp.chat.composer

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.submit
import no.pradhan.agentview.nativeapp.net.SessionInfo
import no.pradhan.agentview.nativeapp.ui.select

// Over the box of a chat that is almost full. Before that nothing in the chat says how full it is.
@Composable
internal fun FullLine(hub: Hub, session: SessionInfo?) {
    // A message on its way, such as the tap on Compact, starts a turn.
    val sending by hub.store.state.select { st -> st.events.lastOrNull()?.sending == true }
    val full = session?.takeIf { it.archived == null }?.let(::almostFull) == true
    if (sending || !full) return
    LineOverBox("This session is almost full", overBox) {
        Button("Compact", { hub.submit("/compact", false) {} }, size = ButtonSize.Sm)
    }
}
