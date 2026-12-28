package no.pradhan.agentview.nativeapp.app.away

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.Banner
import io.github.anshuman13.tilework.Button
import io.github.anshuman13.tilework.ButtonSize
import io.github.anshuman13.tilework.Status
import io.github.anshuman13.tilework.Tokens
import no.pradhan.agentview.nativeapp.app.AWAY_ROUTE
import no.pradhan.agentview.nativeapp.app.MORDINS
import no.pradhan.agentview.nativeapp.app.Place
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.go
import no.pradhan.agentview.nativeapp.app.hub.lookAgain
import no.pradhan.agentview.nativeapp.app.hub.mordinMac
import no.pradhan.agentview.nativeapp.app.hub.seenAt
import no.pradhan.agentview.nativeapp.chat.composer.LineOverBox
import no.pradhan.agentview.nativeapp.chat.composer.overBox
import no.pradhan.agentview.nativeapp.net.Away
import no.pradhan.agentview.nativeapp.settings.usedMac
import no.pradhan.agentview.nativeapp.ui.select

// The one line about the Macs over a page. The page of what is wrong says it itself.
@Composable
internal fun MacLine(hub: Hub, top: Place, away: Away, mordins: Boolean) {
    val inChat by hub.shell.awayInChat.collectAsStateWithLifecycle()
    val room = top.route != AWAY_ROUTE && !(inChat && away == Away.Mac)
    if (room) AwayLine(hub, away, mordins)
    NowOnLine(hub, top, shown = room && away == Away.No)
}

// The same over the box of a session, which then says it itself.
@Composable
internal fun AwayOverBox(hub: Hub) {
    val away by hub.shell.away.collectAsStateWithLifecycle()
    if (away != Away.Mac) return
    DisposableEffect(hub) {
        hub.shell.awayInChat.value = true
        onDispose { hub.shell.awayInChat.value = false }
    }
    val opens = Modifier.clickable(onClickLabel = "Show what is wrong", role = Role.Button) {
        hub.go(Place(AWAY_ROUTE, ""))
    }
    LineOverBox("${usedMac(hub)} does not answer", overBox.then(opens)) {
        Button("Try now", hub::lookAgain, size = ButtonSize.Sm)
    }
}

@Composable
private fun AwayLine(hub: Hub, away: Away, mordins: Boolean) {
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
    val page = Place(AWAY_ROUTE, if (away == Away.Mordin) MORDINS else "")
    val opens = if (away == Away.Network) {
        Modifier
    } else {
        Modifier.clip(RoundedCornerShape(Tokens.radius))
            .clickable(onClickLabel = "Show what is wrong", role = Role.Button) { hub.go(page) }
    }
    Banner(
        line,
        Modifier.padding(horizontal = Tokens.listPad, vertical = Tokens.sp4).then(opens),
        status = Status.Warn,
        action = "Retry".takeIf { away != Away.Network },
        onAction = hub::lookAgain
    )
}
