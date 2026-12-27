package no.pradhan.agentview.nativeapp.app.nav

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.anshuman13.tilework.BadgedIcon
import io.github.anshuman13.tilework.ContentColor
import io.github.anshuman13.tilework.DotState
import io.github.anshuman13.tilework.NavRail
import io.github.anshuman13.tilework.RailItem
import io.github.anshuman13.tilework.StatusDot
import io.github.anshuman13.tilework.Text
import io.github.anshuman13.tilework.TileworkIcon
import io.github.anshuman13.tilework.Tokens
import io.github.anshuman13.tilework.Type
import io.github.anshuman13.tilework.palette
import no.pradhan.agentview.nativeapp.app.Part
import no.pradhan.agentview.nativeapp.app.hub.Hub
import no.pradhan.agentview.nativeapp.app.hub.track
import no.pradhan.agentview.nativeapp.ui.MordinMark

@Composable
private fun PartIcon(part: Part) = when (part) {
    Part.Mordin -> MordinMark()
    Part.Code -> TileworkIcon("code", null, Tokens.iconMd)
}

private fun Hub.tapPart(part: Part) {
    track(if (part == Part.Mordin) "tab:codex" else "tab:sessions")
    move { it.tap(part) }
}

// A chat needs you.
@Composable
private fun waits(hub: Hub, part: Part): Boolean {
    val counts by hub.counts.collectAsStateWithLifecycle()
    return part == Part.Code && counts.waiting > 0
}

@Composable
private fun WaitsDot(modifier: Modifier = Modifier) = StatusDot(DotState.Warn, modifier, "Needs you")

// The switch between Mordin and Code at the bottom of a phone.
@Composable
internal fun PartBar(hub: Hub, on: Part) = Box(
    Modifier.fillMaxWidth().padding(start = Tokens.sp12, end = Tokens.sp12, bottom = Tokens.sp4),
    contentAlignment = Alignment.Center
) {
    Row(
        Modifier.widthIn(max = Tokens.scrollTall).fillMaxWidth().height(Tokens.fab).clip(CircleShape)
            .background(palette.surface).border(Tokens.hairline, palette.borderCard, CircleShape)
            .padding(Tokens.sp2).selectableGroup()
    ) {
        Part.entries.forEach { p -> PartItem(hub, p, p == on, Modifier.weight(1f)) }
    }
}

@Composable
private fun PartItem(hub: Hub, part: Part, on: Boolean, modifier: Modifier = Modifier) {
    val fill by animateColorAsState(if (on) palette.selected else Color.Transparent, tween(Tokens.dur), label = "part")
    val ink = if (on) palette.fgStrong else palette.fgMuted
    Row(
        modifier.fillMaxHeight().clip(CircleShape).background(fill)
            .selectable(on, role = Role.Tab) { hub.tapPart(part) },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Tokens.sp4, Alignment.CenterHorizontally)
    ) {
        ContentColor(ink) { PartIcon(part) }
        Text(part.label, style = Type.body.copy(fontWeight = FontWeight.Medium), color = ink)
        if (waits(hub, part)) WaitsDot()
    }
}

// The same two at the side of a wide window.
@Composable
internal fun PartRail(hub: Hub, on: Part) = NavRail(
    Part.entries.map { p ->
        val waits = waits(hub, p)
        RailItem(p.label, p == on, { hub.tapPart(p) }) {
            BadgedIcon(
                badge = { if (waits) WaitsDot(Modifier.offset(Tokens.sp4, -Tokens.sp4)) }
            ) { PartIcon(p) }
        }
    }
)
