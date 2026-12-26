package no.pradhan.agentview.nativeapp.app.away

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.lookAgain
import no.pradhan.agentview.nativeapp.app.hub.mordinMac
import no.pradhan.agentview.nativeapp.app.hub.seenAt
import no.pradhan.agentview.nativeapp.app.usedMac
import no.pradhan.agentview.nativeapp.net.Away
import no.pradhan.agentview.nativeapp.ui.select

@Composable
internal fun AwayLine(hub: Hub, away: Away, mordins: Boolean) {
    val synced by hub.codex.state.select { it.lastSync }
    val now = System.currentTimeMillis()
    val used = usedMac(hub)
    val seen = if (mordins) synced else hub.seenAt()
    val line = when (away) {
        Away.No -> return
        Away.Network -> noNetworkLine(seen, now)
        Away.Mac -> awayLine(used, seen, now)
        Away.Mordin -> awayLine(hub.mordinMac(), seen, now)
    }
    Banner(
        line,
        Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4),
        status = Status.Warn,
        action = "Retry".takeIf { away != Away.Network },
        onAction = hub::lookAgain
    )
}
