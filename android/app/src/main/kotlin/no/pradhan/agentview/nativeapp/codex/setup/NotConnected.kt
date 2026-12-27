package no.pradhan.agentview.nativeapp.codex.setup

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonVariant
import io.github.anshuman13.tilework.EmptyState
import no.pradhan.agentview.nativeapp.ops.CONNECTORS_URL
import no.pradhan.agentview.nativeapp.ui.openLink

// A page whose source is not connected: what it would give you, and the way to connect it.
@Composable
fun NotConnected(title: String, text: String, modifier: Modifier = Modifier) {
    val link = openLink()
    Box(modifier) {
        EmptyState(title, hint = text, small = false, action = {
            Button("Connect", { link(CONNECTORS_URL) }, variant = ButtonVariant.Filled)
        })
    }
}
